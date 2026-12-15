# Design

## Context

The proposal (proposal.md, under Why) explains the motivation. These are the parts of the pipeline the change touches:

```
click-router --Hit--> stream --> click-tracker --> stream --> click-aggregator --> click_stream (ClickHouse)
  (request,             (geo, UA parse,            (batch insert)        |
   rules)                session, is_unique)                              +--> MVs --> *_daily tables
                                                                         |
conversion-attributor  -- SELECT ... FROM click_stream WHERE id IN ? ----+--> conversion_events
click-aggregator-api   -- reads aggregates --> api/ (access checks, proxy) --> ui/dashboard
```

- **Router:** `RequestData` already holds every request header. `ConditionalModule` sets `context.out_route` to the matched rule's target route. When no rule matches, `out_route` falls back to `main_route` (`flow_router.rs:977`). `Hit` records only `HitRoute::from_route(main_route)` and the final `dest`.
- **Tracker:** this is where user agents are parsed, with uaparser and the vendored `redirect/data/ua-parser/regexes.yaml`. That file already names the in-app browsers of Instagram, Facebook, Facebook Messenger, Twitter, LINE and Snapchat, but not TikTok or LinkedIn.
- **ClickHouse:** migrations under `redirect/click-aggregator-api/migrations` are applied in order by `apply_migrations.sh` and must be idempotent.
  - The aggregate tables follow the rules in 002: grouping columns go in `ORDER BY`, sums use `SimpleAggregateFunction`, distinct counts use `uniqCombined` states.
  - `trackable_clicks_daily` holds conversion denominators. Its `ORDER BY` can't take a new key column in place.
- **Attributor:** the conversion attributor copies a click's dimensions into `conversion_events` when a conversion is attributed. The `conversion_refunds` view carries the original conversion's dimensions with `argMin`.
- **Dashboard:** its period figures come from summing `/v1/stats/daily` rows. That works for sums but not for distinct visitors (see D7).

## Goals / Non-Goals

**Goals:**
- Never send a full referrer URL beyond the router.
- Make the difference between a click that wasn't recorded and a click with no value (direct, or no variant) a property of the data, not of a configured date.
- Ship each service on its own schedule, in any order after the migration, without mislabelling clicks.

**Non-Goals:**
- Renaming API fields such as `unique_clicks`, or changing what the MCP server returns. Only the dashboard labels change.
- Rebuilding `trackable_clicks_daily` or re-sorting any existing table.
- Exact visitor counts. The existing approximate distinct count (`uniqCombined`, within 2%) stays.

## Decisions

### D1. Three new raw columns with a "not recorded" default

```sql
ALTER TABLE click_stream
  ADD COLUMN IF NOT EXISTS referrer_host LowCardinality(String) DEFAULT '_unrecorded',
  ADD COLUMN IF NOT EXISTS in_app        LowCardinality(String) DEFAULT '_unrecorded',
  ADD COLUMN IF NOT EXISTS variant       String                 DEFAULT '_unrecorded';
```

- **Values:**
  - `''` means recorded with no value: direct, no in-app browser, or a route without rules.
  - `'_default'` is the variant of a conditional route when no rule matched.
  - Otherwise the column holds the host, the app slug, or the matched rule's key.
- **Older clicks:** rows stored before the migration, and inserts from an old aggregator that doesn't send the columns, read as `'_unrecorded'`. That is the spec's "not recorded" with no further bookkeeping.
- **Alternative rejected:** a configured "dimension start date" per field. It goes wrong between the migration and the rollout of each service, when clicks get stored without the field. It also needs extra configuration.

### D2. The Hit carries optional fields, and an absent field is not the same as empty

The router adds `referrer_host: Option<String>` and `variant: Option<String>` to `Hit` and always sends `Some(...)`: `Some("")` when there is no value. The tracker and aggregator map `None` (a hit from an old router) to `'_unrecorded'`. Then services that are already deployed can't record "direct" for clicks whose router never looked at the header.

### D3. The router takes the referrer's host and nothing else

- The router reads `Referer`, parses it as a URL and keeps only `host`, lower-cased with a leading `www.` removed. An unparseable value, a missing header, or a URL without a host gives `""`.
- This happens next to `Hit` construction (`flow_router.rs:~788`), with no I/O.
- **Why in the router:** the full URL then never enters the stream, so it is never in Kafka retention, the debug trace or logs. This beats passing the raw header to the tracker.

### D4. Variant from the conditional module

- `ConditionalModule::handle_url_extract` writes the matched rule's **key** into a new `context.variant`. If the main route's policy is `Conditional` and nothing matched (or the branch's route is missing), it writes `"_default"`. Other policies leave it empty.
- **Why the key:** `api/` expands a conditional route into child routes that share its link, one per branch, with `switch = key` and `route_id` cleared (`Route::build_family`). A branch has no route id, so its key is its only stable identifier. Keys are unique within a route and are not renamed when the link is.
- The dashboard labels a variant with the destination of the branch that has that key in the route's current policy, and `_default` with the route's own destination. A key no longer in the policy shows as "Removed branch".

### D5. In-app browser detection in the tracker, from our own short list

- The tracker gets a classifier that matches the raw user agent against a small ordered table and returns an app slug or `""`:
  - instagram, facebook (FBAN/FBAV/FB_IAB), messenger, tiktok (`musical_ly`, `BytedanceWebview`, `trill`), linkedin (`LinkedInApp`), snapchat, twitter, line, pinterest, wechat (`MicroMessenger`)
- It is separate from uaparser, so we can add apps without editing the vendored regexes and without changing `user_agent_family`, which existing breakdowns use.
- The dashboard maps slugs to labels and bundled icons, as the visitor-devices icons already work.

### D6. New aggregate tables (migration 004)

- `clicks_sources_daily`:
  - Key: `(workspace_id, route_id, owner_id, date, source)`.
  - Columns: `total_clicks`, `unique_clicks`, `unique_ips`.
  - The MV derives `source = if(in_app != '', in_app, if(referrer_host = '', '_direct', referrer_host))`. It only sees clicks inserted after it exists, so its rows are recorded values (and `'_unrecorded'` from a lagging aggregator, which the API reports as not recorded).
  - The raw `referrer_host` and `in_app` stay in `click_stream`, so the source rule can be changed later by rebuilding this one table.
- `clicks_variants_daily`:
  - Key: `(workspace_id, route_id, owner_id, date, variant)`.
  - Columns: `total_clicks`, `unique_clicks`, `unique_ips`.
  - The MV filters `variant != ''`.
- `trackable_clicks_variant_daily`:
  - Key: `(workspace_id, route_id, date, variant)`.
  - Column: `clicks`.
  - The MV filters `is_trackable = 1 AND variant != ''`. These are the conversion-rate denominators per variant. It is a new table because `trackable_clicks_daily` can't take a key column in place.
- **Not recorded:** for a period, not-recorded clicks are the route or workspace total from `clicks_daily` minus the recorded total in the new table, plus any `'_unrecorded'` rows.
- **Start date:** the API reports when recording began as the earliest `date` with a recorded value in the new table, across all workspaces, cached in the API.

### D7. A period summary endpoint for Visitors

- `GET /v1/stats/summary` returns, for the filters and period:
  - `total_clicks` and `unique_clicks` (sessions), using `sum()`;
  - `visitors`, using `uniqCombinedMerge(unique_ips)` over `clicks_daily`.
- The dashboard calls it for the current and the previous period. It replaces summing the daily rows for the key figures. Adding up daily distinct counts would break the "counted once across the period" rule.

### D8. Activity heatmap read from `clicks_hourly`

- `GET /v1/stats/activity?tz=<IANA>` groups `clicks_hourly` by `toDayOfWeek(hour, 0, tz)` and `toHour(hour, tz)`. It returns at most 168 cells with clicks and sessions.
- `tz` is bound as a query parameter and checked against ClickHouse's time zone list. An unknown time zone is a 400.
- The browser sends its resolved time zone.
- The table stores UTC hours, so in zones with a half-hour offset each UTC hour goes in the local hour it starts in. That is accurate to 30 minutes.

### D9. Endpoints for sources, variants and per-variant conversions

- `GET /v1/stats/sources` and `GET /v1/stats/variants` take the same filters as the other stats endpoints. They return rows plus `not_recorded` and `recorded_since`.
- Conversion stats gain a `variants` kind:
  - It joins `conversion_events` grouped by `variant` with `trackable_clicks_variant_daily`.
  - It uses the existing rate, incomplete-date and currency logic.
  - Refunds go through `conversion_refunds`, which gains `original_variant`.
  - `trackable_clicks_variant_daily` keeps routes and days only. With a country, device or browser segment set, variant rows still show conversions and revenue, but no clicks or rate rather than a wrong rate.
- `clicks_variants_daily` also keeps plain-route clicks under variant `''`. A route that gains rules later then reports its earlier clicks as "no variant" (`no_variant`), not as not recorded.
- `api/` adds matching proxy routes behind the existing analytics access checks. Nothing new is gated by plan.

### D10. The attributor copies the variant

- `conversion_events` gains `variant String DEFAULT '_unrecorded'`.
- The attributor's click lookup selects `variant` and writes it with the conversion.
- Conversions attributed before this change read as not recorded, consistent with D1.

### D11. Dashboard

- **Key figures:** the tiles become Clicks, Sessions (was Unique Clicks), Visitors, Human %, Bot %, Sessions per click (was Unique Rate) and Active Routes. The Clickstream page's "Unique Visitors" tile is checked and relabelled to match what it counts.
- **New charts on the Dashboard and route analytics:**
  - Traffic Sources: top 10 plus Other, then Direct and Not recorded, with a "since <date>" note.
  - Activity heatmap.
  - Top Destinations.
- **Variants section:** route analytics shows it only for routes with conditional routing.
- **Load errors:** the "will be displayed here" branch in `RouteDetail.tsx` becomes an error state with a Retry button.

## Risks / Trade-offs

- **Many in-app browsers and privacy settings send no Referer, so direct will be large.** → The in-app classifier recovers the biggest social apps. The chart labels the entry "Direct / unknown" rather than implying a typed URL.
- **Referrer hosts have many distinct values (long tail, spam referrers), which inflates `clicks_sources_daily`.** → It is keyed per route per day, so the size is bounded by real traffic. Grouping into Other happens at read time. If growth becomes a problem, the MV can collapse hosts below a threshold later without a spec change.
- **An `android-app://` referrer yields a package name (for example `com.google.android.gm`) as the host.** → It is accepted as a source value. A label map can be added later.
- **Migration 004 only adds columns and new tables and views.** → No existing data is rewritten. `ADD COLUMN ... DEFAULT` is a metadata change on MergeTree.
- **Keys a member did not set are positional (`cond-0`, `cond-1`, ...), so reordering or inserting branches in the API can move a key to another branch.** → Stats follow the key: the dashboard labels it with the branch that has the key now. Asking for explicit keys when editing a split is a possible follow-up, not part of this change.
- **A removed branch's key no longer resolves.** → It shows as "Removed branch" and keeps its counts.
- **Bots inflate sources and variants.** → These breakdowns count all clicks, like the existing breakdowns. Filtering bots stays out of scope.

## Migration Plan

1. Apply ClickHouse migration 004: new columns on `click_stream` and `conversion_events`, the new tables and their MVs, and the refunds view with `original_variant`. Old services keep working because every new column has a default.
2. Deploy the aggregator and tracker that accept and store the new optional `Hit` fields (`None` gives `'_unrecorded'`).
3. Deploy the router that fills `referrer_host` and `variant`. Recorded data starts here.
4. Deploy the attributor that copies `variant`.
5. Deploy click-aggregator-api and api/ with the new endpoints, then the dashboard.

- **Rollback:** each service can be rolled back alone. Older versions ignore the new columns, and clicks they store read as not recorded.
- **Undoing the migration:** drop the new MVs and tables. The columns can stay.

## Open Questions

- What exact label and icon each in-app slug gets on the dashboard. This is presentation only and doesn't change the design.
