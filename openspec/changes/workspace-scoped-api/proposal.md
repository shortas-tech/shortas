# Proposal

## Why

Conversions and API keys take the workspace in the path; routes, statistics and clicks take it as an optional parameter. Leaving it out doesn't fail: the answer covers all routes the caller owns, in every workspace. A route can also exist without a workspace, and deleting a workspace leaves its routes behind, still redirecting, with no page that lists them. There are no live customers yet, so the paths can still change.

## What Changes

- **BREAKING:** the dashboard's requests for routes, statistics and clicks move under `/api/v1/workspaces/{workspace_id}/`, like conversions. The `workspace_id` parameter and the answer across all own routes disappear.
- **BREAKING:** every route belongs to a workspace, enforced by the database. Creating or updating a route no longer takes `workspace_id` in its properties: the path decides.
- A route is only found in its own workspace. Under another one the answer is 404.
- **BREAKING:** deleting a workspace that still has routes is refused with 409 and the number of routes. Today it is deleted and the routes stay behind.
- Moving a route to another workspace becomes its own request, and an action in the dashboard, so that a workspace can be emptied without deleting links people already use. Both workspaces must have the same Owner. Today an update can move a route into another Owner's workspace, where it keeps the old Owner's plan and domain.
- A route's own statistics cover its whole history, also from before a move.
- **BREAKING:** `GET /workspaces/{id}/stats`, which counts routes and members, becomes `/workspaces/{id}/counters`. The name is needed for click statistics.
- Requests that nobody uses go instead of moving: `POST /routes/search/reindex`, which does nothing, and `PUT /routes/bulk`.

Out of scope:
- Domains, certificates, the user, notifications, plans and administration keep their paths. They belong to a person or to the platform, not to a workspace.
- The public API: the key already decides the workspace. The MCP tools: they use the personal workspace unless told otherwise.
- Conversions and API keys of a workspace. They are still deleted with it.
- Moving routes between workspaces of different Owners, and moving several at once.

## Capabilities

### New Capabilities

- `workspace-routes`: how routes belong to workspaces: every route has one, requests name it, who can reach a route, moving a route, and deleting a workspace that still has routes.

### Modified Capabilities

- `api-format`: the example of a misspelled workspace filter comes from the administration API, the only one that still has that filter.
- `click-analytics`: statistics always belong to one workspace, and a route's statistics include clicks from before a move.
- `routes-page`: the actions menu offers moving a route, the edit form says so, and a route of another workspace is explained.
- `admin-panel`, `conversion-definitions`, `dashboard-form-controls`: the scenarios for a route without a workspace go.

## Impact

- **API** (`api/`): routing and controllers for routes, clicks, statistics, workspaces and swapping a route; `RouteService`, `AnalyticsAccess`; the queries that compare a route's workspace as text; one database migration.
- **Dashboard:** `services/api.ts`, the pages that use it, a dialog for moving a route.
- **Scripts and docs:** `infra/custom/seed-*.py`, `ui/docs/screenshots/take.mjs`, `ui/dashboard/test-integration.sh`, `docs/develop/management-api.md`, the guide's page on workspaces.
- Click Router, its messages and the workers don't change. The API and the dashboard have to be deployed together.
