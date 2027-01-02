# Design

## Context

See proposal.md for the motivation. What exists today:

- The click aggregator answers statistics for one conversion at a time. The Management API adds up the `summary` of every conversion that is not a draft, eight at a time (`conversion_stats.rs`).
- Totals count sales on the day of the sale. The per-route breakdown counts them on the day of the click. The two cannot be shown together as shares of one total.
- `totals_sql(Dim::Route)` already groups by route on the day of the sale and keeps sales without a route.
- Clicks per route come from `stats/top-routes`, either the most clicked or up to 100 named routes.
- Periods are worked out separately in the Dashboard, route analytics, `statsPeriod`, `useRoutesPage` and `useConversions`.

The layout follows the Mirror mockup, with the Free and setup views from the combined one. Both are throwaway prototypes in the colours of the Duet look, which was tried and reverted. Only their layout applies: colours, typefaces, lines and spacing come from the ledger rules in `ui/DESIGN.md`.

## Goals / Non-Goals

**Goals:**
- Use the tables there are. No migration.
- One definition of a period and of revenue on every page.

**Non-Goals:**
- Sorting the Routes page by figures, which would need sorting and paging across two databases.
- New layouts for the other pages.

## Decisions

### Two requests in the Management API

- `GET /workspaces/{id}/conversions/stats/routes?from&to` with either `sort` (`revenue`, `clicks`, `conversions`, `revenue_per_click`), `currency` and `limit`, or `route_ids` (at most 100). Returns rows of route, clicks, trackable clicks, conversions, revenue per currency and revenue per click, the part without a route, and the workspace's totals.
- `GET /workspaces/{id}/conversions/stats/daily?from&to&route_id`. Returns one entry per day with conversions and revenue per currency.

Both are added next to `conversions/stats/summary` and use its access checks. Named routes go through `require_routes_in`. Without `currency`, the one with the most conversions is used and returned.

Doing this in the browser from each conversion's statistics was rejected: it needs one request per conversion and repeats the adding up of money outside the server.

### Revenue per route: a new kind `route-totals`

The aggregator gets one more kind beside `summary`: `totals_sql(Dim::Route)` for the period. The API asks for it per conversion, as `workspace_summary` does, and adds the rows up with `Decimal`. The same source as the totals makes the amounts add up.

One query over all conversions would be faster, but each conversion has its own routes and window, and the refunds view takes one conversion. It stays possible later without changing the request. The load test in the tasks decides whether it is needed now.

### Clicks of a route are counted once

A click can be trackable for several conversions. Adding up their trackable clicks would count it several times. Revenue per click therefore divides by the largest number of trackable clicks any one conversion reports for that route, never by their sum. All conversions read the same `trackable_clicks_daily` table, so this is the route's own number wherever at least one conversion covers it.

Its revenue is the existing breakdown by day of the click. Revenue per click is thus the only figure in the ranking on that basis, as on a conversion's own page. The column's help text says so.

### Sorting

By revenue and conversions: sort the added-up rows, take the first 10, then fetch clicks for those. By clicks: take the first 10 from `top-routes`, then look up their revenue. By revenue per click: sort the breakdown rows. When fewer than 10 routes have revenue, the most clicked others fill the rest, so a new customer sees more than one row.

### One period function

`utils/period.ts` replaces the five calculations. It returns `from`, `to` and the preceding period in UTC days: N days including today. 24H stays yesterday and today, because figures are kept per day, and its preceding period is the two days before. Conversions use the same two days there; today they use one.

### Layout

```
+------------------------------------------------------------------+
| logo | workspace v | Dashboard Routes ...   | New route  bell  A |
+------------------------------------------------------------------+
| Dashboard   Dec 3 - Jan 1 (UTC)               24H 7D 30D 90D     |
| [Needs attention, only when needed]                              |
| Clicks 14,820  Conversions 219  Net revenue E11,420 | smaller    |
+------------------------------------------------------------------+
|       clicks  ########## | sale       | ##      net revenue      |
|                     #### | winter-tee | ##########               |
|  600 EUR not linked to a click                                   |
+------------------------------------------------------------------+
| clicks per day / net revenue per day                             |
| Traffic Sources | Top Countries, Top Destinations | Conversions  |
| Devices | Browsers, heatmap, world map (unchanged)               |
+------------------------------------------------------------------+
```

The mockup left out Traffic Sources and everything below it. They stay, below the new sections: nobody asked to lose them.

Between 901 and 1200px the account button shows only the initial and New route only its icon with an accessible name, so the bar fits. At 900px and below the drawer stays as it is.

### Colours

| | Light | Dark |
|---|---|---|
| Clicks: `--bar-fill`, as now | `#2563eb` | `#60a5fa` |
| Net revenue: new `--bar-revenue` | `#059669` | `#34d399` |

The green is the landing page's emerald, so the two match. It is 3.8:1 on white, 3.4:1 on tinted panels and at least 8:1 in the dark theme: enough for bars and lines, too little for small text. Amounts therefore keep the normal text colour, and a green amount still only means a rise.

Until now green was reserved for changes, statuses and the like. Drawing revenue in the blue of the clicks was rejected: under each other in one chart, or stacked on a phone, the two would look like the same figure. Position, headings and the amount beside each bar say which is which without colour.

Conversions and the funnel keep the colours they have today.

### "Routes" stays the word

The mockup says "Links". The product, its addresses, the guide and the API say routes, so renaming is a change of its own and best decided with the rebrand.

### The invitation

Shown from `useEntitlement('conversions')` and the role, reusing `UpgradeHint` and its text for members who are not the Owner. Hide is kept in the browser's storage per workspace; storing it on the server was rejected as too much for one notice. The price comes from the plan catalogue, never from text in the code. The example is a drawing marked "Example", the only green bars on such a page.

While analytics are paused, `AnalyticsPausedPanel` replaces the page's content as today. An Owner who lost the plan keeps seeing past revenue.

### Charts

The two lines are drawn in one SVG by extending `FiguresChart`. No new dependency.

## Risks / Trade-offs

- [Many conversions make the ranking slow: each needs up to two queries] → Load test with 50 conversions and 1,000 routes before the page is built. Target: under 1 second on the local stack. If missed, combine them into one query first.
- [Revenue per click does not equal the row's revenue divided by its clicks] → Help text and the guide explain it. Showing a simpler but different number than on the conversion's page would be worse.
- [A moved route's clicks count in the workspace they happened in, its own page shows all] → Unchanged; the ranking uses the workspace's.
- [Figures change slightly when 31 days become 30] → Intended. No customers yet.
- [People look for Workspaces or API keys in the bar] → They keep their addresses and shortcuts, and the guide is updated.

## Migration Plan

Aggregator, then API, then dashboard: each works with the older one before it. Rollback is the reverse. No data changes.
