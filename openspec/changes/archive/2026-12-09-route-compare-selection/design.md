# Design

## Context

`RoutesPage.tsx` derives the view from the pathname (`parseRoutesPath`) and renders either `RoutesList` (at `/routes`) or `.routes-page.has-detail` = `RoutesRail` + `.rp-detail` for every other view. The rail's routes are the list's current page plus pages appended by "Load more" (`railRoutes`); `activeRoute` is looked up in `railRoutes`, falling back to a single route fetched by id. Below 900px CSS hides `.rp-rail`. Cards open a route via `onClick` on the `<li>` and a `<Link>` on the link text, both of which must not fire from the checkbox.

## Goals / Non-Goals

**Goals:**
- Selection lives in `RoutesPage` (above both list and detail views) so it survives navigation inside the Routes page.
- Compare mode is addressed entirely by the URL; the selection is only the way to build that URL.

**Non-Goals:**
- Aggregated or overlaid stats across routes; each route's analytics are still shown one at a time.
- Select-all / select-page, keyboard range selection, a cap on the number of compared routes.
- Persisting the selection across reloads (the compare URL already is persistent).

## Decisions

**Compare state in a query parameter: `/routes/<id>[/edit|/qr]?compare=<id>,<id>,…`.** `parseRoutesPath` stays pathname-only; a small `parseCompare(search)` returns the ordered, de-duplicated id list, or `null` when absent or with fewer than 2 ids. Compare mode = `compareIds !== null && view !== 'list' && view !== 'new'`. A `routePath(id, sub, compareIds?)` overload appends the parameter, and every in-comparison navigation (rail entry, Edit, QR, Cancel/Escape back to parent, save) uses it so the comparison isn't dropped. Alternative considered: a separate `/routes/compare/...` path — rejected because it would duplicate the detail/edit/qr sub-routes and `parseRoutesPath`.

If the current route id isn't in `compareIds` the page still shows it (deep link edited by hand) but highlights nothing; acceptable.

**Selection as an ordered `RouteDto[]` in `RoutesPage` state.** Keeping the DTOs (not just ids) means a selected route from page 3 can be shown in the rail without refetching. It is cleared in the existing workspace-change effect, and entries are dropped when the route is deleted. `RoutesList` gets `selectedIds: Set<string>`, `onToggleSelect(route)`, `onClearSelection()`, `onCompare()`.

**Resolving compared routes.** `compareRoutes = compareIds.map(id => selected/loaded/fetched lookup)`. Ids not found among the selection, `data.routes` or a `fetchedRoutes` map are fetched with `apiService.routes.get` (one request per missing id, in parallel); ids that 404 are dropped from the rail. `activeRoute` lookup extends to `compareRoutes`. The existing single `fetchedRoute` becomes a `Record<string, RouteDto>` cache to serve both.

**Rail shown only in compare mode.** The `has-detail` layout gains a `with-rail` modifier; without it `.rp-detail` takes the full content width. `RoutesRail` loses `search/onSearch/hasMore/loadingMore/onLoadMore` (the list-following behavior is removed) and receives `routes={compareRoutes}` plus a `routeHref` that carries `?compare=`. `railExtra`/`loadMoreIntoRail` are deleted. "All routes" navigates to `/routes` (selection untouched).

**Narrow viewports.** The same `RoutesRail` component renders; at ≤900px CSS turns `.rp-rail.compare` into a horizontally scrolling row of compact entries above `.rp-detail` (head with search already gone; the "All routes" control is hidden there since `.rs-mobile-back` covers it). This avoids a second component.

**Page layout: the window scrolls.** Detail views let `.app-main` overflow (`.app-main:has(.routes-page.has-detail)`), so the window scrolls and the app layout's footer follows the content at full width. `.rp-rail` is `position: sticky` below the top bar with a viewport-high max height and scrolls its own entries. Alternative considered: scrolling `.rp-detail` itself with its own footer — rejected because the footer then either covered only the detail or floated over the rail.

**Switching keeps the analytics in place.** `RouteDetail` and `RouteConversions` keep the previous figures, dimmed with `content-refreshing`, until the next route's arrive; a request counter drops answers for a route already left. Since the detail element isn't remounted, scroll position and period survive.

**Top countries and browsers merged by name.** The click API reports geography per country, continent and location, and browsers per family and version, so the same name came in several rows and produced duplicate React keys, which made the list grow on each switch. `utils/clickStats.ts` sums rows by name (`clicksByCountry`, `clicksByBrowser`) for both route analytics and the Dashboard.

**Checkbox and selection bar.** A native `<input type="checkbox">` with `aria-label="Select <link>"` as the card's first child; its `onClick` calls `stopPropagation` so the card's open handler doesn't fire. The selection bar sits in `.rp-cards-header` (replacing nothing; it appears to the right of the title) with "N selected", a Clear button and, at N ≥ 2, a primary "Compare" button. Compare navigates to `routePath(selected[0].id, undefined, selectedIds)`.

## Risks / Trade-offs

- [Users who relied on the rail to browse search results lose that] → Intentional per request; the list is the browsing surface. Spec records the removal.
- [Long compare URLs with many routes] → UUIDs are ~36 chars; 50 routes ≈ 1.9 KB, well under URL limits. No cap.
- [A compared route is deleted from another tab] → its fetch 404s and it is dropped from the rail; if it is the current route the page falls back to `/routes` as today.
- [Edit/QR/save handlers forgetting the compare parameter] → all go through `routePath(..., compareIds)`; tests cover edit → save and edit → Escape inside a comparison.
