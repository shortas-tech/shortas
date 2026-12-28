# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- `route_properties.workspace_id` is `VARCHAR(255)`, nullable and without a foreign key. About 20 queries compare it as text, most with `LOWER(p.workspace_id) = w.id::text`. Two of them also handle routes without a workspace (`plan_limits.rs`, `admin_query.rs`).
- `RouteService` grants access to the route's Owner or by membership of its workspace. `AnalyticsAccess` repeats the first check, and falls back to `owner_id = caller` when neither a workspace nor a route is given.
- `RouteService::update` accepts another `workspace_id` when the caller is Admin there, but keeps the old `owner_id`. Every other place takes a route's Owner to be its workspace's Owner.
- `/workspaces/{id}/stats` is taken: it returns the counters from `workspace_stats`.
- The dashboard always has a current workspace once loaded. It sends no `workspace_id` while it is still loading, which today returns figures of all workspaces for a moment.
- ClickHouse stores the workspace with each click and doesn't change it later. The public API already asks for a single route's figures by the route alone for that reason.
- Requests refuse unknown parameters (`api-format`), so a call that still sends `workspace_id` fails instead of being widened.

## Goals / Non-Goals

**Goals:**
- A request without a workspace can't be written, neither in the dashboard's client nor in `RouteService`.
- The database, not only the code, guarantees that a route has a workspace.

**Non-Goals:**
- Redirects from the old paths.
- Changing the shape of answers. `properties.workspace_id` stays in them.
- Changing Click Router's contract. It still gets the workspace as optional text.

## Decisions

### 1. Paths

Under `/api/v1/workspaces/{workspace_id}/`:

| Today | New |
|---|---|
| `routes`, `routes/bulk`, `routes/search`, `routes/suggest-link` | the same |
| `routes/{id}`, `routes/{id}/qr/...`, `routes/{id}/swap` | `routes/{route_id}`, ... |
| `PUT routes/{id}` with another `workspace_id` | `POST routes/{route_id}/move` with `{ "workspace_id": "..." }` |
| `clickstream` | the same |
| `stats`, `stats/...` | the same |
| `workspaces/{id}/stats` | `counters` |

The other requests under `workspaces/{id}` keep their paths; their parameter is renamed to `workspace_id` in the description, so that all of them are described alike. `POST routes/search/reindex` and `PUT routes/bulk` are removed.

`swap` needs only the suspended route to be in the named workspace. The active one may be in any workspace of the same Owner, as today.

*Alternative:* keep `routes/{id}` flat, because the ID is enough to find a route. Fewer paths change, but then access to one route and to the list would follow different rules again, and conversions already work the other way.

### 2. One check for the workspace

A hoop on `workspaces/{workspace_id}` for these paths parses the ID, loads the caller's membership and puts a `WorkspaceScope { workspace_id, user_id }` in the depot. An ID that isn't a UUID is 400, no membership is 403. Handlers read the scope and no parameter. `conversions` and `api_keys` keep their own checks; changing them has no use here.

`RouteService` methods take the workspace: `get(workspace, id, user)`, `list(workspace, ...)` and so on. A route is loaded with `WHERE id = $1 AND workspace_id = $2`, so one from elsewhere is simply not found (404). The services check the role themselves, so the scope doesn't carry it, because the public API and the MCP tools call them without the hoop.

The Owner shortcut goes. The Owner of a route is always the Owner of its workspace, so membership gives the same answer. `route_owner_filter`, `validate_workspace_id` and `resolve_owner_filter` disappear, and with them the case without a workspace.

The MCP tools find a link by ID in any workspace the user belongs to. They keep that: a lookup by ID that returns the route's workspace, followed by the same service calls.

### 3. The database guarantees the workspace

One migration:

1. Routes without an existing workspace get their Owner's personal workspace.
2. The column becomes `UUID NOT NULL REFERENCES workspaces(id) ON DELETE RESTRICT`, and `idx_route_properties_workspace_lower` goes.

If a route's Owner has no personal workspace, step 2 fails and nothing changes. That is better than deleting a link silently. The local database has no such routes.

In Rust, `RouteProperties.workspace_id` becomes `Uuid`. The compiler then finds every place that treats it as optional. All `LOWER(...)` and `::text` comparisons become plain ones.

*Alternative:* only check in the service. The race between creating a route and deleting its workspace would stay, and a missed path could still store a route without one.

### 4. Deleting a workspace

`WorkspaceRepository::delete` takes the workspace's lock (`lock_for_conversions`), counts its main routes and returns a conflict with the number. Creating a route takes the same lock shared, so the count holds until the deletion commits. The foreign key stays as a second guarantee, for variants too; its error is reported as a conflict, in both directions. The answer is 409 `CONFLICT` with a message such as "This workspace still has 3 routes. Move or delete them first.", which the dashboard already shows.

### 5. Moving a route

`RouteService::move_to(from, route, to, user)`:

1. The caller has to be Owner or Admin in both workspaces, and neither may be suspended.
2. Both workspaces need the same Owner. That keeps the route's Owner, plan and domain right without changing them. The route limit isn't affected, because it counts per Owner.
3. In one transaction: take both workspaces' locks in the order of their IDs, change the workspace, take the route out of the old workspace's `conversion_routes`, refresh its coverage, and adjust `workspace_stats` of both.
4. Send the route to Click Router and queue it for search indexing, as an update does.

Conversions that listed the route are sent to Click Router again with a new version, because it keeps the list of routes and ignores a version it already has. An edit that was read before the move and saved after it answers 404, so it can't bring the route back.

Taking it out of `conversion_routes` matters: `count_routes` compares a conversion's routes with its workspace, so the conversion couldn't be saved any more otherwise. `all_routes` stays false, so an emptied list covers nothing rather than everything.

The dashboard offers the workspaces from its list that have the same `owner_id` and in which the user is Owner or Admin. Workspaces in the API's answers don't say who their Owner is, so they get an `owner_id`.

*Alternative:* leave moving out, since no page offers it today. Then the only way to delete a workspace with routes is to delete links that may be printed somewhere.

### 6. Statistics

With `route_id` or `route_ids`, the routes are checked against the workspace first, and Click Aggregator is asked by route alone. Otherwise it is asked by workspace. `owner_id` is no longer sent. The analytics entitlement is checked on the workspace in both cases. The click list follows the same rule.

### 7. The dashboard's client

The functions for routes, clicks and statistics take the workspace ID as a required first argument. Pages wait for the current workspace instead of asking without one. TypeScript finds the calls that were missed.

Switching the workspace leads back to the route list today. When the page says that a route isn't in this workspace, it stays on that address instead, so that switching to the right workspace shows the route.

The unused client functions for bulk requests and reindexing go.

## Risks / Trade-offs

- [`/workspaces/{id}/stats` keeps existing with another meaning] → The dashboard's call for the counters is renamed in the same step, and a test checks the shape of both answers.
- [An address of a route in another workspace opens today and will show a message instead] → The page says why and what to do. Conversions already behave like this.
- [Taking two locks for a move can deadlock with another move] → They are always taken in the same order; a database test moves routes in both directions at once.
- [The migration rewrites the column and locks the table] → There are no live customers.
- [A workspace suspended by the plan is read-only, so its Owner can't empty it to delete it] → Swap it with an active one or upgrade first. The message about its routes and the docs say what to do.
- [Members of the new workspace see a moved route's earlier clicks] → Intended: the Owner is the same, and the history belongs to the link.

## Migration Plan

Deploy the API, which runs the migration, together with the dashboard. An old dashboard tab gets 404 until it is reloaded. Going back needs the former API and a migration that turns the column into text again; the data stays usable.
