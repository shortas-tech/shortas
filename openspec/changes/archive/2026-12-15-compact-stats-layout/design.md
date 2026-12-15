# Design

## Context

- **Pages:** both live in `ui/dashboard`.
  - `DashboardUnified.tsx` renders: key figures, `ConversionsTile` (always a card), Needs Attention (always a card), Clicks Over Time, map with Top Countries, three pies (Devices, Browsers, Traffic Type), `TrafficSources` with `TopDestinations`, `ActivityHeatmap`, Top Performing Routes (8-column table).
  - `routes/RouteDetail.tsx` renders: key figures, `RouteConversions` (always a card), Clicks Over Time, `RouteVariants`, Sources with Destinations, heatmap, map with Countries, three pies.
- **Rows:** `.section-row.two-cols` is a two-track grid that stacks below 1100px. A card that renders `null` (Top Destinations with `onlyIfSeveral`) leaves its track empty.
- **Bar lists:** `ClickInsights.tsx` already has a `BarList` (icon, name, bar, value, percent) and `sourceRows(stats, top = 10)`.
- **Conversions:** `ConversionsTile` loads the workspace conversion summary; `RouteConversions` loads per-conversion summaries for the route. Each owns its own request and empty state.

## Goals / Non-Goals

**Goals:**
- No full-size card without content; no half-empty row.
- The same section order on both pages, from the most used down.
- One look for ranked lists: sources, devices and browsers all use `BarList`.

**Non-Goals:**
- New figures, endpoints or API changes.
- Changing the Clicks Over Time chart, the heatmap or the world map themselves.
- The Clickstream page and the conversion analytics pages.

## Decisions

**D1. Pages own the conversion data; tile and card only render it.**
- A `useWorkspaceConversions(workspaceId, period)` hook and a `useRouteConversions(workspaceId, routeId, range)` hook move the existing requests out of `ConversionsTile` and `RouteConversions`.
- Each page calls its hook once and passes the result to:
  - a key-figure tile (`ConversionsStat`: count, or 0 with a setup link);
  - the revenue tiles;
  - the card, which renders `null` when the period has no conversions.
- Alternative considered: let each component fetch. Rejected, because it would double the requests and the tile and card could disagree.

**D2. Lone cards span their row in CSS.**
- `.section-row.two-cols > :only-child { grid-column: 1 / -1 }`
- `.section-row:empty { display: none }`
- These work because absent cards render `null`, leaving no element.
- Alternative considered: compute the row's class in each page. Rejected as more code, and easy to forget for the next pair.

**D3. Compact sources through `sourceRows`.**
- `TrafficSources` keeps `expanded` state:
  - Collapsed: `sourceRows(data, 5)`.
  - Expanded: `sourceRows(data, 10)`.
- The not-recorded entry leaves the rows and becomes a footnote line ("N clicks have no recorded source, from before DATE"), which also replaces the current "recorded since" description.
- "Show all" appears only when there are more than five named sources.
- The expanded state resets when the period or route changes.

**D4. Devices and Browsers as bar lists.**
- They reuse `BarList` with the page's existing `clicks_by_device` and `clicks_by_browser` data.
- Device rows keep the device-type icons; browser rows use the browser icons already used in Clickstream.
- The pie chart code and the Traffic Type card (`trafficTypeStats`) are removed from both pages.

**D5. Needs Attention as a strip.**
- A compact block under the key figures: one line per blocked route or unverified domain, keeping the existing links and "+N more".
- It renders nothing when the count is 0.

**D6. Order.**
- Both pages follow the spec order.
- Top Performing Routes stays full width because its 8 columns don't fit half a row; it moves to third place.
- Pairs:
  - Sources with Top Countries.
  - Top Destinations with the Conversions card.
  - Devices with Browsers.
- The world map gets its own full-width row at the bottom.

## Risks / Trade-offs

- **Late-loading conversion card shifts the content below it.** → Mitigation: it sits in the lower half of the page, and the tile shows a loading placeholder in the key figures, so the top doesn't jump.
- **Members who relied on the full sources list.** → Mitigation: one click on "Show all"; the API and the limit of 100 are unchanged.
- **Pie charts gave proportions at a glance.** → Mitigation: bar lists show the share as a percentage and a bar, which compares better.
- **Tests and mocks that expect the old order or the Traffic Type card.** → Updated in the same change.
