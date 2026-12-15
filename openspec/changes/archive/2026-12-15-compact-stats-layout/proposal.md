# Proposal

## Why

The Dashboard and route analytics spend their best space on blocks that often say nothing, and push the useful charts down. A full-width Conversions card sits right under the key figures even when there are no conversions, or the route isn't tracked at all. A full-width Needs Attention card mostly says "All clear". Traffic Sources lists up to 13 rows, and its neighbour stretches to match. On a route with one destination, half of that row is empty. The Traffic Type pie repeats the Human and Bot tiles, and Top Performing Routes, one of the most used lists, is at the very bottom.

## What Changes

- **Empty blocks give up their space:**
  - Needs Attention becomes a slim strip under the key figures, shown only when a route or domain needs attention.
  - The Conversions card is shown only when there are conversions in the period. Otherwise conversions take at most one line or one tile:
    - **Dashboard:** a Conversions tile among the key figures when the workspace has conversions. When it has none, a one-line "Create a conversion" nudge for members who can manage conversions, and nothing for anyone else.
    - **Route analytics:** a Conversions tile when an active conversion covers the route, showing 0 with a setup link when there were none in the period. Nothing when the route isn't tracked.
- **Traffic Sources is compact:** the five largest sources and Direct, then Other, with a "Show all" control that expands to today's full list. Clicks from before sources were recorded become a one-line note instead of a bar.
- **No half-empty rows:** when one card of a two-card row is missing (a single-destination route, no conversions), the other card takes the whole row.
- **Useful charts first:**
  - **Dashboard:** key figures, Clicks Over Time, Top Performing Routes, Sources with Top Countries, Destinations with Conversions, Devices with Browsers, the activity heatmap, then the world map.
  - **Route analytics:** key figures, Clicks Over Time, Variants, Sources with Top Countries, Destinations with Conversions, Devices with Browsers, the heatmap, then the world map.
- **Lighter distribution charts:**
  - Devices and Browsers become compact bar lists, in the same style as Traffic Sources.
  - The Traffic Type pie is removed on both pages, since the Human and Bot tiles already show the split.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `click-analytics-views`: adds the section order of the Dashboard and route analytics, full-width cards when a row's partner is absent, and Needs Attention only when something needs it.
- `traffic-sources`: Traffic Sources shows the five largest sources by default, with the full list on request.
- `conversion-analytics`: the Dashboard tile and route conversions take space only when they have something to show.
- `visitor-devices`: the Devices chart becomes a bar list with one row per device type.
- `dashboard-mobile-layout`: the narrow-viewport chart requirement no longer names the removed Traffic Type card, and covers the Needs Attention strip.

## Impact

- `ui/dashboard`:
  - `DashboardUnified.tsx` and `routes/RouteDetail.tsx` (section order, removals).
  - `analytics/ClickInsights.tsx` (compact sources, bar lists for devices and browsers).
  - `conversions/ConversionsTile.tsx` and `RouteConversions.tsx` (empty states, key-figure tiles).
  - `DesignSystem.css` (lone cards span their row).
  - Their tests.
- No API or backend changes; every figure comes from the endpoints already used.
