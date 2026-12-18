# Tasks

## 1. Schema

- [x] 1.1 Add a migration for `routes.admin_blocked_at|admin_block_reason|admin_blocked_by`, `users.blocked_at|blocked_reason|blocked_by` and the `admin_audit_log` table with its three indexes (design 1, 4, 5); verify with `sqlx migrate run` on a fresh database and on one with existing routes, which keep their status
- [x] 1.2 Add the new fields to the `Route` and user entities and repositories, defaulting to none; verify `cargo test -p api` passes unchanged

## 2. Audit log

- [x] 2.1 Add an audit repository that inserts entries inside a caller's transaction and lists them with filters and keyset pagination; it has no update or delete method. Verify with repository tests for insert, each filter and paging
- [x] 2.2 Move the existing `/admin/plans` and `/admin/users/{id}/plan|grants` writes onto transactional service methods that record before, after and actor; verify with tests that each write leaves one entry and that a failed insert rolls the change back (admin-audit "Recording fails")
- [x] 2.3 Add `GET /admin/audit` with actor, action, target and date filters; verify with controller tests, including forbidden for a non-administrator

## 3. Remove owner unblock

- [x] 3.1 Remove `RouteService::unblock`, `POST /routes/{id}/unblock` and its OpenAPI entry, and update the tests that used it (`unblock_on_a_suspended_*` become administrator unblock tests in group 4); verify `cargo test -p api` passes and the generated OpenAPI no longer lists `unblock_route`
- [x] 3.2 Remove Unblock from the routes page actions menu and `api.ts`, and show on blocked cards that only an administrator can lift the block; verify with `RoutesPage.test.tsx` cases for an active route, a read-only workspace and a safety-blocked route (routes-page "Actions on a blocked route")
- [x] 3.3 Update the API docs under `docs/` to drop owner unblock; verify the page no longer mentions it

## 4. Administrator route block

- [x] 4.1 Extend `served()` with the precedence admin block, owner blocked, plan, then stored status (design 1); verify with unit tests for each combination, including that a passing safety check and a plan restore keep an administrator's block
- [x] 4.2 Add `POST /admin/routes/{id}/block|unblock` with a required reason (1 to 500 characters). Each blocks or unblocks the main route and its variants, propagates the change to the router and writes an audit entry. Unblock also clears a safety block (design 2). Verify with service and controller tests for each route-blocking scenario, including forbidden for a workspace Owner
- [x] 4.3 The click router sends a route blocked by an administrator to the pages service's blocked page with the reason `admin` and does not redirect it. No reason-specific wording or router changes: the blocked page stays as it is, like the 404 and index pages (dropped on 2026-12-18 at the user's request)
- [x] 4.4 Show "blocked by an administrator" with a contact-support note on dashboard route cards and the route page, without the administrator's free-text reason; verify with a dashboard component test

## 5. User block

- [x] 5.1 Add the blocked-user check to the auth middleware with a 30 s cache. It returns `403 account_suspended` on everything except `GET /user`, which reports `isBlocked`. Verify with middleware tests for a blocked user calling routes, `GET /user` and an MCP tool
- [x] 5.2 Add `POST /admin/users/{id}/block|unblock` with a required reason. They refuse to block an administrator or the caller, invalidate the cache, enqueue `ReconcileOwnerBlock` and write an audit entry. Verify with service and controller tests for each user-blocking scenario
- [x] 5.3 Implement the `ReconcileOwnerBlock` outbox handler, which re-propagates the main routes of every workspace the user owns in batches; verify with a test that blocking an owner sends their routes blocked and leaves a workspace they're only a member of untouched, and that unblocking keeps safety- and plan-blocked routes blocked
- [x] 5.4 Show an "account suspended" screen in the dashboard when `GET /user` reports `isBlocked` or any call returns `account_suspended`; verify with an `App` test that no workspace data loads

## 6. Admin read API

- [x] 6.1 Add `admin_query_repo` with the overview counts (users total, per plan and blocked; workspaces; domains; main routes by effective status, using the same precedence as `served()`); verify with repository tests for the admin-panel overview scenarios, including a route with several blocks counted once
- [x] 6.2 Add `GET /admin/overview` with a 30 s cache; verify with a controller test and forbidden for a non-administrator
- [x] 6.3 Add `GET /admin/users` and `GET /admin/users/{id}` (search, plan and blocked filters, owned workspaces, route count, grants with their source, effective entitlements); verify with controller tests for search and the blocked filter
- [x] 6.4 Add `GET /admin/routes` (status, reason, owner and domain filters, search, keyset pagination); verify with controller tests for each status filter and the owner filter
- [x] 6.5 Add a test that walks every `/admin/*` route and asserts forbidden for a caller without the realm role `admin`, including a workspace Admin
- [x] 6.6 Document the `/admin/*` endpoints in the API docs under `docs/`; verify that every endpoint added in groups 2, 4, 5 and 6 is listed

## 7. Admin app

- [x] 7.1 Scaffold `ui/admin` (CRA and TypeScript, keycloak-js, API client, layout with Overview, Users, Routes and Audit), with a Dockerfile and a service in `ui/docker-compose.yml` on port 3003 (3000 to 3002 are the dashboard, Grafana and the landing page); verify `npm test` and `npm run build` pass and the container serves the app
- [x] 7.2 Add the `shortas-admin` client to `infra/custom/keycloak/realm-export.json` and give `testuser` the `admin` realm role in the local seed; verify that signing in locally reaches the overview, and that a non-administrator sees the restricted message
- [x] 7.3 Build the Overview page; verify with a component test that renders users per plan and routes by status from a mocked response
- [x] 7.4 Build the Users list and the user page: plan change, grant editor validated like the API, block and unblock with required reason and confirmation, audit history, and a link to their routes. Verify with component tests for granting a feature, removing a grant, an invalid grant and blocking without a reason
- [x] 7.5 Build the Routes list and the route page with block and unblock (reason and confirmation) and audit history; verify with component tests for the status filter and blocking
- [x] 7.6 Build the Audit page with filters; verify with a component test for filtering by administrator
- [x] 7.7 Add the admin app to the deployment docs and the Hetzner and AWS infrastructure (image, Keycloak client, how to grant the `admin` role); verify the documented steps match the compose and realm files
  - Done for local and both Hetzner targets: image, compose service, Caddy site, `admin-setup.sh` (role, client, redirect, `ADMIN_EMAILS`), env examples and `docs/deployment/admin-panel.md`. **AWS: decided 2026-12-18 to keep the panel Keycloak-only.** It signs in with Cognito, which neither the UI apps (keycloak-js only) nor the API's admin check (Keycloak `realm_access.roles`, not `cognito:groups`) support, so plan administration is already unusable there. Cognito support (sign-in for every UI app, `cognito:groups` roles in the API) belongs in its own change; the deployment docs say the panel is not available on AWS yet.

## 8. Integration

- [x] 8.1 On the local stack, block a route and a user from the admin app and confirm the short URLs show the blocked page within a minute, the owner's dashboard shows the block with no Unblock, and the audit page lists both actions; then unblock both and confirm the routes redirect again
  - Run on 2026-12-18 in headless Chromium against the local stack, with a throwaway second user. Route block: blocked page (410, `reason=admin`) after 8 s; owner's dashboard says an administrator blocked it, with no Unblock. User block: API returns `403 ACCOUNT_SUSPENDED`, `/user/me` returns `is_blocked: true`, and the dashboard shows the suspension screen. Their route was **not** blocked at first: `ClickRouterClient::bulk_upsert` sent bare links and the router keys routes by `domain%2Flink`. That also affected plan suspensions, and is now fixed and tested. After the fix the route was blocked within 6 s. Audit page listed every action; after unblocking, both routes redirected again at once. A non-administrator sees only "Not a system administrator".

## Workflow follow-up

- Archive the change after implementation and review, syncing the new and modified specs.
