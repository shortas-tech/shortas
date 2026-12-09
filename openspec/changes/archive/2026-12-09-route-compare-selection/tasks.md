# Tasks

Run tests from `ui/dashboard` with `CI=true npx react-scripts test --watchAll=false src/components/routes`.

## 1. Compare URL helpers

- [x] 1.1 Add `parseCompare(search)` (ordered, de-duplicated ids; `null` when absent or fewer than 2) and extend `routePath(id, sub?, compareIds?)` to append `?compare=…` in `RoutesPage.tsx`; verify with unit tests for both helpers (round trip, duplicates, single id → null, encoding)

## 2. Selection on the route cards

- [x] 2.1 Hold the ordered selection (`RouteDto[]`) in `RoutesPage`, clear it on workspace change and drop deleted routes; pass `selectedIds`, `onToggleSelect`, `onClearSelection` and `onCompare` to `RoutesList`; verify with a test that switching workspace clears the selection
- [x] 2.2 Add a checkbox (`aria-label="Select <link>"`) as the first element of each card in `RoutesList.tsx` that toggles selection without opening the route; verify with `RoutesList.test.tsx` tests that ticking leaves the URL at `/routes` and a ticked route stays ticked after paging away and back
- [x] 2.3 Add the selection bar in the cards header ("N selected", Clear, and Compare only at N ≥ 2) plus checkbox/bar styles in `RoutesPage.css`; verify with tests for 1 selected (no Compare), 2 selected (Compare shown) and Clear hiding the bar

## 3. Compare mode and rail

- [x] 3.1 Compute compare mode from the URL; resolve `compareRoutes` from the selection, loaded page and a per-id fetched-route cache, fetching missing ids in parallel and dropping ones that fail; replace the single `fetchedRoute` with the cache; verify with a test that opening a compare URL whose routes aren't on page 1 lists them in the rail in URL order
- [x] 3.2 Make Compare navigate to the first selected route with `?compare=` in selection order; verify with a test that selecting `beta`, `alpha`, `gamma` then Compare opens `beta` with the rail listing exactly those three in that order
- [x] 3.3 Render `RoutesRail` only in compare mode (add a `with-rail` modifier; detail full-width otherwise); remove the rail's search field and Load more, and `railExtra`/`loadMoreIntoRail`; rail entries keep `?compare=`; "All routes" returns to `/routes` keeping the selection; verify by rewriting the `RoutesPage rail` tests: no rail on `/routes/r1`, `/routes/new` and `/routes/r1/edit`; rail entry switches route and keeps the comparison; list filter doesn't change rail contents; back keeps checkboxes ticked
- [x] 3.4 Carry `compareIds` through Edit, QR, Cancel/Escape to parent and save navigations so the comparison and dimmed rail persist; verify with tests that edit inside a comparison shows the dimmed rail and Escape returns to `/routes/<id>?compare=…`
- [x] 3.5 Make a single card click / link open `/routes/<id>` with no `compare` parameter; verify with the existing "Open a route" test asserting no `routes-rail` is rendered

- [x] 3.6 Keep the analytics and conversions figures, dimmed, while the next compared route loads instead of replacing them with a loading placeholder, and ignore answers for a route already left; verify with tests that switching keeps the previous figures without a spinner until the new ones arrive, and that a slower answer for the earlier route doesn't overwrite them

- [x] 3.7 Let the window scroll on Routes detail views with a sticky rail, and leave the footer to the app layout after the content at full width; verify with tests that the footer follows the content on detail, edit and QR views, and in the browser that the rail stays in view while scrolling
- [x] 3.8 Sum top countries and browsers per name in a shared `clickStats` helper used by route analytics and the Dashboard; verify with unit tests and a test that switching compared routes back and forth leaves each country listed once
- [x] 3.9 Remove the divider under the route analytics header and match the Dashboard's vertical spacing; verify in the browser

## 4. Narrow viewports

- [x] 4.1 In `RoutesPage.css` at ≤900px, show `.rp-rail.compare` as a horizontally scrolling strip above the detail (hide its "All routes" control; keep `.rp-rail` hidden otherwise); verify in the browser at 375px that a comparison shows the strip, tapping an entry switches route, and the page doesn't scroll horizontally

## 5. Integration check

- [x] 5.1 Run the full dashboard test suite and `npx tsc --noEmit`, then in the running app select three routes across two pages, compare, switch routes, edit one and cancel, and return to the list; verify all pass and the behavior matches the specs
