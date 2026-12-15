# Tasks

## 1. Shared pieces

- [x] 1.1 Add `.section-row.two-cols > :only-child { grid-column: 1 / -1 }` and `.section-row:empty { display: none }` to `DesignSystem.css`. Verify: a component test renders a two-column row with one child and checks that the class rules are present, and the single-destination route test sees no empty row.
- [x] 1.2 Make `TrafficSources` compact: five largest plus Direct and Other, "Show all"/"Show fewer" when there are more than five named sources, reset on scope or period change, and the not-recorded clicks as a footnote line. Verify: `ClickInsights.test.tsx` cases for 25 sources (collapsed, expanded), 3 sources (no control) and 40 not-recorded clicks (footnote, no bar).
- [x] 1.3 Export `BarList` and add `DeviceBars` and `BrowserBars` cards built on it, with device-type and browser icons. Verify: tests that iPhone and Pixel clicks add up to one Mobile row with the mobile icon, and that browsers are listed largest first.

## 2. Conversions take space only with content

- [x] 2.1 Move the requests into `useWorkspaceConversions` and `useRouteConversions` hooks. Add a `ConversionsStat` key-figure tile (count, revenue tiles per currency, 0 with a setup link). Make `ConversionsTile` and `RouteConversions` render `null` when the period has no conversions. Verify: tests for no conversions defined (one-line offer for managers, nothing for read-only members), defined but none in the period (tile 0, no card), and 12 conversions (tile 12, card listed).
- [x] 2.2 Route analytics: tile only when an active conversion covers the route, linking to setup at 0, and nothing when the route isn't tracked. Verify: `RoutesPage.test.tsx` cases for a covered route with none, an untracked route and a route with conversions.

## 3. Dashboard

- [x] 3.1 Replace the Needs Attention card with a strip under the key figures, shown only when something needs attention. Verify: `DashboardDevices.test.tsx` (or a new dashboard test) checks there's no strip when all clear, and that a blocked route is listed with a link to `/routes/:id`.
- [x] 3.2 Reorder the Dashboard:
  1. Key figures with the strip.
  2. Clicks Over Time.
  3. Top Performing Routes.
  4. Sources beside Top Countries.
  5. Top Destinations beside Conversions.
  6. Devices beside Browsers.
  7. Heatmap (not for 24H).
  8. World map.

  Remove the Traffic Type card and the pie charts. Verify: a test reads the section headings in order, and no "Traffic Type" heading is present.

## 4. Route analytics

- [x] 4.1 Reorder route analytics:
  1. Key figures.
  2. Clicks Over Time.
  3. Variants.
  4. Sources beside Top Countries.
  5. Top Destinations beside Conversions.
  6. Devices beside Browsers.
  7. Heatmap.
  8. World map.

  Remove Traffic Type and the pies. Verify: `RoutesPage.test.tsx` reads the headings in order, and a single-destination route without conversions shows no Top Destinations or Conversions and no empty row.

## 5. Checks

- [x] 5.1 Run the dashboard checks. Verify: `npx tsc --noEmit` exits 0, and `CI=true npx react-scripts test --watchAll=false` passes.
- [ ] 5.2 Look at both pages on the local stack at desktop width and at 360px, with and without conversions. Verify: no empty card or half-empty row, the order matches the spec, and lists stay inside their cards on the phone width (screenshots or a description in the PR).
