# Tasks

## 1. Personal workspace is the one the user owns

- [x] 1.1 Add `AND uw.role = 'Owner'` to `get_system_workspace` in `api/src/infrastructure/repositories/workspace_repo.rs`. Add a repo test where the user is a Member of another user's System workspace and gets `None`, and another where the user owns one and is also a member of someone else's, and gets their own. Verify with `cargo test -p api workspace_repo`.
- [x] 1.2 Verify the initialization flow end to end in the local stack. Sign up a new user through an invitation to another user's personal workspace and accept it. The dashboard should send them through setup, and afterwards they own a "Personal" workspace and are still a member of the other one (check `/workspaces` and the `user_workspaces` rows).

## 2. Inviter gets an in-app "joined" notification

- [x] 2.1 Add `workers/notification-templates/workspace.invite_accepted/` containing `metadata.json` (`"channels": ["in_app"]`, `required_context`: `workspace_name`, `invitee_name`) and `in_app.hbs` (`{{invitee_name}} joined "{{workspace_name}}"`). Add a worker test next to `test_render_real_invite_created_subject_template` that renders the real `in_app.hbs` and checks the metadata has no `email` channel. Verify with `cargo test -p notification-worker`.
- [x] 2.2 In `accept_invitation_internal` (`api/src/presentation/controllers/invitations.rs`), after the membership is created, queue `OutboxMessage::notify("workspace.invite_accepted", { user_id: invitation.invited_by, email: None }, { workspace_id, workspace_name, invitee_name })`. Leave out `invitation_id` (design decision 3). `invitee_name` is the profile name, else email, else "Someone". `workspace_name` falls back to "the workspace". Ignore errors from queueing the event. Verify with `cargo build -p api`.
- [x] 2.3 Add controller tests for the accept path, using mocks in the style of `plans.rs`. A successful accept queues exactly one `workspace.invite_accepted` event to the inviter whose context has no `invitation_id`. The already-member and member-limit paths queue none. Verify with `cargo test -p api invitations`.
- [x] 2.4 In `docs/index.md`, extend the Workspaces line to say the inviter is notified in-app when an invitee joins, and check the page renders.

## 3. Notification bell marks informational notifications read on open

- [x] 3.1 In `ui/dashboard/src/components/NotificationBell.tsx`, when the panel opens, set every `Unread` notification to `Read` in local state, whatever its kind. Then call `apiService.notifications.markRead` for each without waiting, ignoring failures. Verify by checking in the browser that the badge clears on open and that a read invite still offers Accept and Decline.
- [x] 3.2 Extend `ui/dashboard/src/components/NotificationBell.test.tsx` with three cases. Opening the panel marks a joined notification read and calls `markRead` once. A pending invite is marked read too and still offers Accept and Decline. A rejected `markRead` shows no error toast. Verify with the dashboard test run, `npm test -- NotificationBell`, from `ui/dashboard`.

## 4. Integration check

- [x] 4.1 In the local stack, with the worker and template sync running: Alice invites Bob and Bob accepts through the email link. Then Alice invites Carol and Carol accepts from the bell. Alice's bell shows both "joined" notifications, no email is sent for either, and opening the bell clears the badge, which stays clear after a reload.

## Workflow follow-up

- Deploy `notification-worker` (which syncs templates to object storage) before or together with the API. See the design Migration Plan.
- Archive the change after review and deploy.
