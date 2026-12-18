# Design

## Context

See proposal.md for why. The pieces this design builds on:

- System administrators are users with the Keycloak realm role `admin`. `UserProfile::is_admin()` already reads it, and `/admin/plans` and `/admin/users/{id}/plan|grants` (`plan_admin.rs`) already enforce it.
- A route's own state is `routes.status` (`Active` or `Blocked(Reasoned(reason))`), which safety checks and, until now, the owner's unblock write. Plan suspension is stored apart from it (`routes.suspended_by_plan`, `route_domains.suspended_by_plan`) and applied only when the route is sent to the router, by `served()` in `route_service.rs`. Plan changes reach the router through outbox messages that re-propagate the affected routes.
- `users` is filled in lazily by the auth middleware. Workspaces have one Owner. Routes belong to workspaces, not to users.
- The dashboard is a Create React App served by nginx, configured through `REACT_APP_*` variables in `ui/docker-compose.yml`. The realm is defined in `infra/custom/keycloak/realm-export.json`.

## Goals / Non-Goals

**Goals:**
- Reuse the plan-suspension overlay for administrator route blocks and user blocks, so the router and its protocol don't change.
- Keep everything an administrator can do behind one API prefix (`/admin`) and one role check.
- Write each audit entry in the same transaction as the change it records.

**Non-Goals:**
- Service health (router, tracker, workers). Grafana already covers it.
- Click totals or any ClickHouse query from the admin panel.
- Disabling Keycloak accounts, deleting users or workspaces, or editing a user's routes.
- Administrator roles finer than `admin`.

## Decisions

### 1. Administrator route block as an overlay column, not a status
Add `routes.admin_blocked_at TIMESTAMPTZ NULL`, `admin_block_reason TEXT NULL` and `admin_blocked_by VARCHAR NULL`, used only on `main` rows. `served()` is extended with a fixed precedence:

```
admin block on route  -> Blocked("admin")
owner blocked         -> Blocked("admin")
plan suspension       -> Blocked("plan")        (existing)
otherwise             -> stored status          (safety or Active)
```

*Why:* writing `status = Blocked` would be overwritten by the safety pipeline, and the spec requires that a passing check doesn't lift an administrator's block. The overlay is already proven for plans and keeps the router unchanged. *Alternative:* a third `RouteStatus` variant. That would change the router's data model and every consumer of the status.

The router receives the fixed reason `admin`, never the administrator's free-text reason, which stays private (route-blocking spec). The router proxies the pages service's blocked page as it is, like the 404 and index pages; no router or page change.

### 2. Administrator unblock clears both blocks
`POST /admin/routes/{id}/unblock` clears the `admin_*` columns and, if `status` is `Blocked`, sets it to `Active`. The next regular check (24 h) re-blocks a route whose destination is still unsafe. *Alternative:* queue an immediate safety check on unblock. That would make it impossible to override a Safe Browsing false positive, which is the main reason an administrator would unblock a safety-blocked route.

### 3. Owner unblock removed outright
Remove `RouteService::unblock`, `POST /routes/{id}/unblock`, its OpenAPI entry, `api.ts`'s unblock call and the menu item. Keeping the endpoint and returning forbidden was considered, but nothing else calls it (the MCP server exposes no unblock tool), so removing it is simpler and the generated API docs stay accurate. A request to the removed path gets the router's not found.

### 4. User block stored on `users`, enforced in two places
Add `users.blocked_at`, `blocked_reason` and `blocked_by`.

- **API:** after the JWT is validated, the auth middleware looks up the blocked state. It uses a short in-process cache (30 s TTL, invalidated on the instance that handles the block) so a block takes effect within one minute without a database read on every request. A blocked user gets `403` with code `account_suspended` on every route except `GET /user`, which returns `isBlocked: true` so the dashboard can show the suspended screen. The MCP server goes through the same middleware.
- **Router:** blocking or unblocking enqueues one outbox message, `ReconcileOwnerBlock { user_id }`. Its handler re-propagates every main route in every workspace the user owns, which `served()` then marks blocked or not. This reuses the plan reconciler's batching.

*Alternative:* disable the account in Keycloak (option C). That needs a realm-admin service account and secret, and the user couldn't see why they were locked out. Rejected in exploration.

Administrators can't be blocked. The API refuses to block a user whose cached profile or last token showed the `admin` role, and also refuses to block the caller.

### 5. Audit log table written in the same transaction
```
admin_audit_log(
  id UUID PK, at TIMESTAMPTZ, actor_id VARCHAR, actor_email VARCHAR,
  action VARCHAR,           -- plan.create, user.plan.set, user.grant.set, route.block, ...
  target_type VARCHAR, target_id VARCHAR,
  before JSONB NULL, after JSONB NULL, reason TEXT NULL)
```
Indexed on `(target_type, target_id, at DESC)`, `(actor_id, at DESC)` and `(at DESC)`. The service methods behind `/admin/*` take a transaction, apply the change, insert the entry and commit, so a failed insert rolls the change back (admin-audit spec). The existing plan and grant endpoints are moved onto this path. No update or delete statement exists for the table. Revoking UPDATE and DELETE from the API database role is left to deployment (see Migration Plan).

### 6. Admin read endpoints query Postgres directly
New `admin_query_repo` for cross-tenant reads, kept apart from the tenant-scoped repositories so no tenant query can accidentally lose its workspace filter:

- `GET /admin/overview`: users by plan (`GROUP BY plan_id`), blocked users, workspaces, domains, and route counts by effective status over `switch = 'main'` rows, using the same precedence as `served()`, written once as SQL `CASE`. Cached for 30 s.
- `GET /admin/users?q=&plan=&blocked=&cursor=`, `GET /admin/users/{id}`
- `GET /admin/routes?status=&reason=&owner=&domain=&q=&cursor=`
- `GET /admin/audit?actor=&action=&target_type=&target_id=&from=&to=&cursor=`
- `POST /admin/users/{id}/block|unblock`, `POST /admin/routes/{id}/block|unblock`, with body `{ reason }` (required, 1 to 500 characters)

Lists use keyset pagination on `(created_at, id)` or `(at, id)`. Search uses `ILIKE`. A trigram index can be added later if it proves slow.

### 7. Separate app `ui/admin`
A new Create React App (same toolchain, TypeScript and `keycloak-js` setup as the dashboard, copied rather than shared for now), served by its own nginx container on port 3003 (the dashboard, Grafana and the landing page already use 3000 to 3002 locally). It has its own Keycloak client `shortas-admin` in the existing realm, so sessions and redirect URIs are separate from the dashboard. Requiring the role client-side is only a convenience. The API is the real check. Pages: Overview, Users (list and detail with plan, grants, block and history), Routes (list and detail with block and history), Audit.

*Alternative:* an `/admin` section inside the dashboard. Rejected by the user. A separate deployable can also be kept off the public internet.

## Risks / Trade-offs

- [Owner unblock removal locks out users hit by a Safe Browsing false positive until an administrator acts] → Blocked cards say to contact support. The admin routes list can be filtered to safety-blocked routes so they can be reviewed.
- [Blocking an owner also blocks routes that innocent members created in that workspace] → Accepted in exploration as the intended abuse response. The user page shows how many routes a block will affect before confirming.
- [The blocked-user cache makes a block take up to 30 s on other API instances] → Within the one-minute requirement. The router side is driven by the outbox, not the cache.
- [A large owner (thousands of routes) makes reconciliation slow] → The handler batches the way the plan reconciler does. The spec allows one minute, and the outbox retries.
- [Cross-tenant queries bypass the workspace scoping that protects tenants] → They live only in `admin_query_repo`, reachable only from `/admin/*` handlers behind the role check, with a test that each such handler refuses non-administrators.
- [Copying the dashboard's auth and API client into `ui/admin` duplicates code] → Accepted for now. Extract a shared package if a third app appears.

## Migration Plan

1. Migration adds the `routes.admin_*` and `users.blocked_*` columns (nullable, no backfill) and `admin_audit_log`.
2. Deploy the API with the admin endpoints and the new `served()` precedence. Existing routes are unaffected because all new columns are null.
3. In the same release, remove owner unblock from the API and the dashboard. Routes owners had unblocked keep their current status. No data change is needed.
4. Add the `shortas-admin` client to `realm-export.json` and to the Hetzner/AWS Keycloak setup, deploy `ui/admin`, and give the `admin` realm role to the operators.
5. Optionally revoke UPDATE and DELETE on `admin_audit_log` from the API's database role.

Rollback: redeploy the previous API and dashboard. The new columns and table are ignored by old code. Routes blocked by an administrator would start redirecting again, so lift or re-check them before rolling back.
