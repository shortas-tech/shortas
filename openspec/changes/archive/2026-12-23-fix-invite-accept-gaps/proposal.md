# Proposal

## Why

Accepting a workspace invitation has two gaps. The person who sent the invite is never told that it was accepted, so they have to check the members list to find out. And a user whose first workspace is someone else's personal workspace never gets a personal workspace of their own: the system mistakes the shared one for theirs, so it skips setup and doesn't create one.

## What Changes

- When an invitee accepts an invitation, the inviter receives an in-app notification that the user joined the workspace. No email is sent.
- The dashboard's notification bell marks every unread notification read when the panel is opened, whatever its kind, so the unread badge means "new since you last looked". Read invitations can still be accepted or declined from the list.
- A user counts as having a personal workspace only when they *own* a personal (System) workspace. Being a member of someone else's personal workspace no longer counts, so initialization creates the user's own one. Users already affected get theirs on their next dashboard load.

Out of scope: notifying on decline, notifying admins other than the inviter, and email for the "joined" notification.

## Capabilities

### New Capabilities
- `workspace-invitations`: what happens when an invitation is accepted, including telling the inviter.
- `personal-workspace`: every user owns exactly one personal workspace, whatever other workspaces they belong to.
- `notification-center`: how the dashboard's notification bell counts and clears unread notifications.

### Modified Capabilities
(none)

## Impact

- `api/src/infrastructure/repositories/workspace_repo.rs`: `get_system_workspace` matches only a System workspace the user owns. This affects `POST /user/initialize` and `GET /user/initialization-status`.
- `api/src/presentation/controllers/invitations.rs`: accepting an invitation queues a `workspace.invite_accepted` notification event through the outbox.
- `workers/notification-templates/workspace.invite_accepted/`: new template set, in-app channel only.
- `ui/dashboard/src/components/NotificationBell.tsx`: opening the panel marks all unread notifications read, using the existing `POST /notifications/{id}/read`.
- No schema migration, no new API endpoints.
