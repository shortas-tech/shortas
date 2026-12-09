# Proposal

## Why

Every route detail view shows a rail with the whole list's results, so the rail appears whether or not the user wants to move between routes, and it can't be narrowed to the handful of routes someone actually wants to look at side by side. Users want to pick a few routes and flip between their stats, and see a single route's stats on their own the rest of the time.

## What Changes

- Each route card on `/routes` gets a checkbox. Ticking it selects the route without opening it. The selection survives paging, search, filter and sort changes, and is cleared when the workspace changes.
- While routes are selected, the list shows how many are selected and a control to clear the selection. With two or more selected, it shows a **Compare** button.
- **Compare** opens the first selected route's analytics with the rail beside it, listing only the selected routes, in the order they were selected. Selecting a rail entry switches to that route's analytics and stays in the comparison. The comparison is in the URL (`/routes/<id>?compare=<id>,<id>,…`), so reloading or sharing the link restores it.
- **BREAKING (UI behavior)**: opening a single route (clicking its card or link, or a deep link without `compare`) shows its analytics at full width with **no rail**. The same holds for `/routes/new`, `/routes/<id>/edit` and `/routes/<id>/qr` unless they were reached from a comparison.
- The comparison rail has no search field and no "Load more": it lists exactly the selected routes. It keeps the "All routes" control, which returns to `/routes` with the selection kept.
- At viewport widths of 900px and below, a comparison shows the selected routes as a horizontally scrolling strip above the analytics instead of the side rail.

## Capabilities

### New Capabilities
<!-- none -->

### Modified Capabilities
- `routes-page`: route cards gain a selection checkbox; new requirements for the selection bar and the Compare action; the rail is shown only in a comparison and lists only the compared routes (replaces "Route rail beside detail views" and "Rail follows the list's results"); "Rail inactive while editing" applies only to edits started from a comparison.
- `dashboard-mobile-layout`: "Routes page shows one pane at a time on narrow viewports" changes — above 900px the rail appears only in a comparison, and at 900px and below a comparison shows its routes as a strip above the detail pane.

## Impact

- `ui/dashboard/src/components/routes/RoutesPage.tsx`: selection state, compare URL parameter, rail shown only in compare mode, resolving compared routes that aren't loaded.
- `ui/dashboard/src/components/routes/RoutesList.tsx`: checkbox per card, selection bar with count, Clear and Compare.
- `ui/dashboard/src/components/routes/RoutesRail.tsx`: compare-only rail (no search / load more), links that keep the `compare` parameter.
- `ui/dashboard/src/components/routes/RoutesPage.css`: checkbox, selection bar, full-width detail without rail, narrow-viewport compare strip.
- Tests: `RoutesPage.test.tsx`, `RoutesList.test.tsx` (existing rail tests rewritten for compare mode).
- No API or backend changes: compared routes missing from the loaded page are fetched with the existing get-route endpoint.
