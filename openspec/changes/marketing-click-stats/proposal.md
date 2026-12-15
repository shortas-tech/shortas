# Proposal

## Why

Marketers use short links to answer two questions: where their traffic comes from, and which version of a campaign wins. Today we can answer neither. The router never reads the Referer header. When a conditional route splits traffic (for example a `rnd` A/B split), it records only the parent route and the final URL, not which branch served the click.

Meanwhile, figures we already store go unused. Hourly clicks, top destinations, distinct visitors and session counts are aggregated or recorded, but the dashboard never shows them. The "Unique Clicks" tile also counts a returning visitor again after 30 minutes, which marketers read as people.

## What Changes

- Each click records its **traffic source**: the referring site's host, or direct when there is none, and the in-app browser it came from when the user agent names one (for example Instagram or TikTok).
- Each click on a conditional route records its **variant**: the target route its rule sent it to, or the default destination when no rule matched.
- New breakdowns of clicks, unique clicks and visitors by traffic source and by variant, for a workspace and for a route.
- Conversions on a conditional route are reported per variant, with conversion rate. This makes A/B splits measurable end to end.
- Breakdowns by a dimension that was recorded only from a certain date say so, instead of reporting older clicks as direct or default.
- The Dashboard and route analytics show data that is already stored:
  - an hour-of-day by day-of-week activity heatmap;
  - top destinations;
  - distinct visitors next to clicks, with the session-based "unique" figure labelled for what it is.
- Route analytics replaces its "Analytics for … will be displayed here" placeholder with real content.
- **Not included:** UTM and query-string capture, QR-scan attribution, language breakdown, per-plan gating of the new stats, and backfilling sources or variants for clicks made before this change.

## Capabilities

### New Capabilities
- `traffic-sources`: how a click's source (referrer host, direct, in-app browser) is recorded and classified, and how source breakdowns are reported and shown.
- `routing-variants`: recording which variant of a conditional route served each click, and reporting clicks and conversions per variant.
- `click-analytics-views`: which click charts and figures the Dashboard and route analytics show, and how they label clicks, unique clicks and visitors.

### Modified Capabilities
- `click-analytics`:
  - breakdowns now also cover traffic source and variant;
  - the click-ID lookup returns a click's source and variant for attribution;
  - dimensions added after launch report when their recording started.

## Impact

- **Router** (`redirect/click-router`): read the Referer header and record the matched rule's target route in `Hit`.
- **Tracker and aggregator** (`redirect/click-tracker`, `redirect/click-aggregator`): carry the new fields in `ClickStreamItem`.
- **ClickHouse** (`redirect/click-aggregator-api/migrations`):
  - new `click_stream` columns;
  - new daily aggregate tables and materialized views for sources and variants;
  - a weekday-by-hour read over `clicks_hourly`.
- **click-aggregator-api**: new stats endpoints for sources and variants, and per-variant conversion stats.
- **api/**: proxy the new endpoints behind the existing analytics access checks.
- **Dashboard** (`ui/dashboard`):
  - Dashboard and route analytics charts;
  - KPI tile labels;
  - the route analytics placeholder.
- **Privacy:** only the referrer's host is aggregated. Full referrer URLs are not stored.
