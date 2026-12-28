# Tasks

## 1. Every route has a workspace

- [x] 1.1 Add the migration of design decision 3. Verify with a database test that starts from the former schema: a route without a workspace, and one whose workspace is gone, get their Owner's personal workspace; a route whose Owner has none makes the migration fail and leaves the data unchanged.
- [x] 1.2 Make `RouteProperties.workspace_id` a `Uuid` and turn the text comparisons in the repositories into plain ones, removing the cases without a workspace. Verify with the API's database tests, and that the JSON sent to Click Router is unchanged.
- [x] 1.3 Refuse deleting a workspace with routes as in design decision 4. Verify with database tests: main routes count and variants don't, blocked and suspended routes count, a workspace with only a conversion and a key is deleted, and creating a route while the workspace is being deleted ends in one of the two allowed results.

## 2. Access by workspace

- [x] 2.1 Add the hoop and `WorkspaceScope` of design decision 2. Verify with tests for an invalid ID (400), a stranger (403), each role, and a preflight request.
- [x] 2.2 Give `RouteService` and `AnalyticsAccess` the workspace as a required argument and remove the Owner shortcut and the fallback to own routes. Verify with their unit tests, including a route of another workspace (404) and a deletion of several routes with one from elsewhere.
- [x] 2.3 Adjust the public API and the MCP tools to the changed services. Verify that their existing tests pass without changing what they expect.

## 3. Routes and moving

- [x] 3.1 Move the requests for routes, QR settings, link suggestions, search, bulk creation and deletion, and swapping under the workspace. Refuse `workspace_id` in properties. Remove reindexing and `PUT routes/bulk`. Verify with a request test per path for a member, a stranger and a route of another workspace, and that the former paths answer 404.
- [x] 3.2 Add moving a route as in design decision 5. Verify with tests for each scenario of "Moving a route", and database tests for coverage, `conversion_routes`, the counters of both workspaces, and two moves in opposite directions at once.
- [x] 3.3 In the dashboard, give the route functions a required workspace, wait for the current workspace, and remove the unused functions. Verify with the type check and the tests of the routes pages, the route form, the QR designer and the conversion route picker.
- [x] 3.4 Add the Move action and its dialog, and the edit form's hint. Verify with component tests for the scenarios of "Move a route" and "Route actions menu", on a narrow viewport too.
- [x] 3.5 Show the message for a route that isn't in the current workspace, and stay on the address when the workspace is switched from there. Verify with component tests for both scenarios.
- [x] 3.6 Use the new paths in `infra/custom/seed-dashboard-data.py`, `seed-paging-routes.py`, `ui/docs/screenshots/take.mjs` and `ui/dashboard/test-integration.sh`. Verify by running the first three against the local stack with a temporary account.

## 4. Statistics and clicks

- [x] 4.1 Rename the workspace counters to `counters`, in the API and the dashboard. Verify with a test of the answer's shape and the Dashboard page's tests.
- [x] 4.2 Move `stats` and `clickstream` under the workspace and apply design decision 6. Verify with tests that a workspace's figures are asked by workspace, a route's by route alone, a route of another workspace is 404, and `workspace_id` as a parameter is refused.
- [x] 4.3 Give the dashboard's functions for statistics and clicks a required workspace. Verify with the type check, the analytics tests, and a test that no figures are requested before the workspace is known.

## 5. Documentation

- [x] 5.1 Update `docs/develop/management-api.md`: endpoint groups, access by workspace, moving a route, and refused deletions. Verify with the docs check.
- [x] 5.2 Update the guide's page on workspaces: moving a link, and what to do when a workspace can't be deleted. Verify with the guide's build and tests.

## 6. Together

- [x] 6.1 Search the API, the UIs, the scripts and the docs for the former paths. Verify that none is left outside the archive and tests of refusals.
- [x] 6.2 On the local stack, with temporary accounts: create a conditional route, move it to a second workspace, open it, and check its statistics and both Dashboards; try to delete a workspace with routes, empty it and delete it; do the same reads as Admin, User and stranger. Open every page of the dashboard. Verify that no request is answered with an unexpected 4xx.
- [x] 6.3 Run all tests of the API, the dashboard, the admin panel and the guide, the type checks, and `openspec validate workspace-scoped-api --strict`. Verify that everything passes.
