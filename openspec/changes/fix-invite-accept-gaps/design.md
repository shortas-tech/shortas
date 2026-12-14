# Design

## Context

See proposal.md for the motivation. Relevant current state:

- **Notifications are template-driven.** A controller queues `OutboxMessage::notify(<template key>, recipient, context)`. The notification worker loads `workers/notification-templates/<key>/` and delivers on each channel listed in `metadata.json`. The in-app channel stores a row with `rendered_text`, which needs `recipient.user_id`. Today only `workspace.invite_created` exists.
- **Accept path.** `accept_invitation_internal` (`api/src/presentation/controllers/invitations.rs`) handles both the bell and the email-link flows. It returns early, with no new membership, when the user is already a member. It also returns early when `add_member_limited` refuses, which leaves the invitation pending. Only the success path reaches `mark_accepted`.
- **Notification statuses** are `Unread`, then `Read` or `Actioned`. `POST /notifications/{id}/read` exists, and so does `apiService.notifications.markRead`, but `NotificationBell.tsx` never calls them. Until now every notification was an invite, and accepting or declining it set it to `Actioned`.
- **`mark_actioned_by_invitation(id)`** actions every notification whose `payload->>'invitation_id'` equals the id, whoever the recipient is.
- **Personal workspace.** `WorkspaceRepository::get_system_workspace` joins `user_workspaces` on `type = 'System'` without checking the role. Its only callers are `initialize_user` and `get_initialization_status`. `personal_workspace_id` (MCP) already filters on `Owner` and is unaffected.

## Goals / Non-Goals

**Goals:**
- The joined notification goes through the existing outbox/worker pipeline. The worker needs no new code path.
- The personal-workspace fix stays in the one repository query both callers already share.

**Non-Goals:**
- Changing the notification data model, the statuses or the read endpoint.
- Repairing affected users with a migration. The existing setup flow repairs them once the query is fixed.

## Decisions

### 1. New template key `workspace.invite_accepted`, in-app only
A new folder `workers/notification-templates/workspace.invite_accepted/` with:
- `metadata.json`: `"channels": ["in_app"]` and `required_context` set to `workspace_name` and `invitee_name`.
- `in_app.hbs`: `{{invitee_name}} joined "{{workspace_name}}"`

Because the channels come from the metadata, the worker sends no email without any code change. *Alternative:* create the notification row directly in the controller. Rejected because it bypasses rendering and retries, and diverges from how `invite_created` works.

### 2. Queue the event only on the success path
The event is queued in `accept_invitation_internal` right after the membership is created, next to `mark_accepted`. The recipient is `{ user_id: invitation.invited_by, email: None }`. Both early returns (already a member, limit or suspended) come before this point, so the "no joined notification" requirement needs no extra checks. A second accept from another tab takes the already-member branch, so it cannot produce a duplicate.

`invitee_name` comes from the accepting user's profile (`depot.user_profile()`: name, else email, else "Someone"), the same way `create_invitation` gets `inviter_name`. `workspace_name` needs a `workspace_repo.get_by_id` lookup, because the invitation holds only the id. If the lookup fails, it falls back to "the workspace". Like `create_invitation`, a failure to queue the event is ignored (`let _ =`) and does not fail the accept.

### 3. The joined payload does not carry `invitation_id`
The context includes `workspace_id`, not `invitation_id`. Otherwise `mark_actioned_by_invitation` would also action the inviter's joined notification whenever it runs for that invitation, for example on a later already-member accept. The bell would never show it as unread. *Alternative:* narrow `mark_actioned_by_invitation` by type. That is a larger change to shared behaviour for no gain.

### 4. Bell: mark everything read on open
When the panel goes from closed to open, `NotificationBell` takes every loaded notification with `status === 'Unread'`, whatever its kind. The read logic does not depend on notification types, so a new kind of notification needs no change here. Invitations stay answerable: Accept and Decline show for any notification that carries an `invitation_id` and is not `Actioned`, and accepting or declining moves a `Read` invite to `Actioned` as before. The bell updates them to `Read` in local state straight away so the badge clears, and calls `markRead` for each without waiting. Failures are ignored, consistent with the bell's silent polling. The next poll shows the server's actual state. *Alternatives:* keep pending invites unread until answered (rejected: it ties the read logic to notification kinds); a generic "needs action" flag declared by the template (rejected for now: needs a new field through worker, table and DTO); a per-item dismiss or "Mark all read" control (extra UI).

Calling once per notification is acceptable: the list is capped at 50, and in practice only a few will be unread at once. A bulk endpoint can come later if needed.

### 5. Owner check inside `get_system_workspace`
Add `AND uw.role = 'Owner'` to the query. Both callers already mean "the user's own personal workspace", as their comments say. Correcting the shared query fixes both, and the trait's contract stays the same. *Alternative:* switch both callers to `personal_workspace_id`. Rejected because it needs two queries and loses the `Workspace` entity that `initialize_user` returns.

## Risks / Trade-offs

- [The inviter has since left the workspace or deleted their account] → The notification is still delivered to their user id. If the user no longer exists, the in-app insert may fail and the event goes through retries to the dead queue, like any undeliverable event. This is acceptable for a rare case.
- [A user could own a System workspace through an unusual path] → `create_system_workspace` is the only creator of System workspaces, and it always adds the owner. No data shape was found where the user owns none but still expects one.
- [A user sees several unread notifications at once, so the bell sends a burst of `markRead` calls] → Bounded at 50 requests, fire-and-forget.

## Migration Plan

No schema or data migration. The worker reads templates from object storage, and `infra/aws/scripts/deploy-services.sh` syncs `workers/notification-templates/` to the bucket only when `notification-worker` is deployed. This change therefore needs a worker deploy, even though the worker's code does not change. Locally, the `notification-templates-sync` compose service does the same. Deploy the worker (template sync) before or together with the API. If the API goes first, events for the missing template fail and are retried, then dead-lettered once retries run out. Rollback is a plain revert, and any rows already in `notifications` keep rendering from `rendered_text`.
