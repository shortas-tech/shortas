# Proposal

## Why

System administrators have no way to see the state of the service or act on it. The admin API for plans and grants exists, but there is no screen for it. Nobody can see how many users there are on each plan or which routes are blocked across tenants, and nobody can stop a malicious user or route. Route owners can also unblock a route that Safe Browsing flagged, which defeats the safety check and would defeat any block an administrator sets.

## What Changes

- New **admin panel**: a separate web app, open only to system administrators (Keycloak realm role `admin`). It shows:
  - an overview: users in total and per plan, blocked users, workspaces, domains, routes by status (active, blocked by safety check, blocked by an administrator, suspended by plan)
  - a users list: search, plan, grants, owned workspaces, route count, blocked state
  - a routes list across all workspaces: status, block reason, owner, workspace, filterable by status and reason
  - an audit log of administrator actions
- Administrators can change a user's plan and add or remove **extra plan features (grants)** from the panel, using the existing admin API.
- Administrators can **block and unblock a route**. An administrator's block is kept apart from the route's own status, like plan suspension, so nothing the owner does can lift it.
- Administrators can **block and unblock a user**. While blocked, every route in a workspace the user owns is served as blocked, and the API refuses all of that user's requests with "account suspended". They can still sign in and see why.
- Every administrator change (plan, grant, route block or unblock, user block or unblock, plan create, edit or delete) is written to an **audit log** with who, what, target, before, after, reason and time.
- **BREAKING**: route owners can no longer unblock a route. The Unblock action and the `POST /routes/{id}/unblock` endpoint for owners are removed. A route blocked by a safety check stays blocked until an administrator unblocks it.

## Capabilities

### New Capabilities
- `admin-panel`: the administrator app, its access rule, the overview figures, and the users, routes and audit views
- `route-blocking`: who can block and unblock a route, how an administrator's block coexists with safety blocks and plan suspension, and what owners see
- `user-blocking`: blocking a malicious user, its effect on their API access and on the routes in workspaces they own, and lifting it
- `admin-audit`: the record kept of every administrator change and how it is read

### Modified Capabilities
- `route-safety`: a blocked route that passes a later check stays blocked until an administrator unblocks it, not a user
- `routes-page`: the actions menu no longer offers Unblock; a blocked route shows its reason and that only an administrator can lift it
- `plan-enforcement`: the requirements that describe a user unblocking a plan-suspended route are reworded for administrator unblocks and administrator blocks

## Impact

- **API** (`api/`): new `/admin/*` endpoints for overview, users, routes, blocks and audit, next to `plan_admin.rs`. Blocked-user check in the auth middleware. Owner unblock removed from `routes.rs` and `route_service.rs`. `served()` gains the administrator and owner-blocked overlays. Audit entries are written for the existing plan and grant endpoints.
- **Database**: migrations for administrator block columns on `routes`, a blocked state on `users`, and an `admin_audit_log` table.
- **Router**: no protocol change. Routes reach it as blocked with a new reason, `admin`; it proxies the existing blocked page from the pages service, unchanged.
- **Dashboard** (`ui/dashboard`): remove Unblock from the routes page and `api.ts`, show the administrator block reason, and handle the "account suspended" response.
- **New app** (`ui/admin`): its own Keycloak client in the existing realm, plus build, Docker image and compose and deploy wiring.
- **MCP server**: no change. It already exposes no unblock or admin tools.
- **Docs**: API reference (owner unblock removed, admin endpoints) and deployment (new app, Keycloak client, how to grant the `admin` role).
