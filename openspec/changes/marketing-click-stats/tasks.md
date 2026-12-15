# Tasks

## 1. ClickHouse schema (migration 004)

- [x] 1.1 Add `redirect/click-aggregator-api/migrations/004_click_sources_variants.sql`. It adds `referrer_host`, `in_app` and `variant` to `click_stream`, and `variant` to `conversion_events`, each `DEFAULT '_unrecorded'` and `IF NOT EXISTS` (design D1, D10). Verify by applying it twice to the local stack with no error, and `DESCRIBE click_stream` shows the columns.
- [x] 1.2 In the same migration, create `clicks_sources_daily`, `clicks_variants_daily` and `trackable_clicks_variant_daily` with their MVs, following the 002 rules (design D6). Verify that inserting test clicks with known hosts, apps and variants in several batches, then running `OPTIMIZE ... FINAL`, gives the same counts before and after the merge.
- [x] 1.3 Recreate the `conversion_refunds` view with `original_variant`, and confirm the existing refund columns are unchanged. Verify the existing `conversion_stats_store_tests` still pass against the migrated schema.
- [x] 1.4 Document the new columns' value conventions (`''`, `'_default'`, `'_unrecorded'`) in the migration's header comment, as 001 and 002 do. Verify by reading the comment against design D1.

## 2. Tracker and aggregator carry the new fields

- [x] 2.1 Add optional `referrer_host` and `variant` to the hit model the tracker reads, and add `referrer_host`, `in_app` and `variant` to `ClickStreamItem`. A missing field maps to `'_unrecorded'` (design D2). Verify with a unit test like `items_without_is_trackable_still_parse`: an old hit parses and stores `'_unrecorded'`, and `Some("")` stores `''`.
- [x] 2.2 Add the in-app browser classifier to click-tracker. It matches the raw user agent against the design D5 table and fills `in_app`. Verify with unit tests on real UA strings for each listed app, plus desktop Chrome and mobile Safari returning `''`.
- [x] 2.3 Write the new columns in the aggregator's ClickHouse insert. Verify with an aggregator test against local ClickHouse that a stored click has the expected `referrer_host`, `in_app` and `variant`.

## 3. Router records referrer host and variant

- [x] 3.1 Extract the referrer host from the `Referer` header near `Hit` construction: lower-case it, strip a leading `www.`, and use `""` when the header is missing, invalid or has no host (design D3). Verify with unit tests covering the spec scenarios: a query and fragment are dropped, `www.` is stripped, no header gives `""`, a garbage value gives `""`.
- [x] 3.2 Set `context.variant` in `ConditionalModule`: the matched rule's key, or `"_default"` when a conditional route matches nothing, and empty for other policies (design D4). Add both fields to `Hit`, always sent as `Some`. Verify with flow-router tests for a `rnd` split, a conditional route with no match, and a basic route.
- [x] 3.3 Confirm the debug trace and logs never contain the full Referer. Verify that a debug-route test's logged hit JSON contains only the host.

## 4. Conversion attributor copies the variant

- [x] 4.1 Select `variant` in the attributor's click lookup and write it to `conversion_events`. Verify with `store_tests`: a conversion for a variant-B click is stored with variant B, and one for an old click with `'_unrecorded'`.

## 5. Stats API (click-aggregator-api)

- [x] 5.1 Add `GET /v1/stats/summary`, with clicks, sessions and visitors via `uniqCombinedMerge` over the period (design D7). Verify with a `clickstream_store_tests` case: one IP clicking on 7 days gives visitors = 1 and clicks = 7.
- [x] 5.2 Add `GET /v1/stats/activity?tz=` returning weekday and hour cells; an unknown `tz` gives 400 (design D8). Verify with tests: a 07:00 UTC click lands in hour 9 for `Europe/Kyiv` in winter, and `tz=Nowhere/Fake` is rejected.
- [x] 5.3 Add `GET /v1/stats/sources` and `GET /v1/stats/variants`, returning rows, `not_recorded` and `recorded_since` (design D6, D9). Verify with tests for the spec scenarios: two sources, an uneven 60/40 split, and a period spanning the launch counting older clicks as not recorded.
- [x] 5.4 Add the `variants` conversion stats kind, using the existing rate, incomplete-date, currency and refund rules (design D9). Verify with a `conversion_stats_store_tests` case: 25/500 versus 40/500 gives 5% and 8%, and a refund lowers only its own variant's revenue.

## 6. API proxy (api/)

- [x] 6.1 Add client methods and routes in `api/` for summary, activity, sources, variants and the variants conversion kind, behind the existing analytics access checks. Verify with wiremock tests in `click_aggregator.rs` that each call reaches the right path and query, and that paused-analytics workspaces get the same refusal as the other stats.

## 7. Dashboard: key figures and existing data

- [x] 7.1 Switch the Dashboard and route analytics key figures to `/stats/summary`. Rename them to Clicks, Sessions, Visitors and Sessions per click, keeping the previous-period comparison. Verify by component test, or by running the app, that no tile reads "Unique Clicks" and the 7-day visitor scenario shows 1 visitor.
- [x] 7.2 Check what the Clickstream page's "Unique Visitors" tile counts, and relabel it so that no "unique" label is session-based. Verify by reading the `/clickstream/stats` query it uses.
- [x] 7.3 Add the activity heatmap to the Dashboard and route analytics, sending the browser's time zone and hidden for 24H. Verify by running the app: it renders for 7D/30D/90D and is absent for 24H.
- [x] 7.4 Add Top Destinations to the Dashboard and route analytics, wiring the existing `getTopDestinations`. Route analytics shows it only for more than one destination. Verify on the local stack with a single-destination route and a route with rules.
- [x] 7.5 Replace the "Analytics for … will be displayed here" branch in `RouteDetail.tsx` with an error state and Retry. A route with no clicks shows zeros and empty states. Verify by forcing the request to fail, and with a new route.

## 8. Dashboard: sources and variants

- [x] 8.1 Add the Traffic Sources chart to the Dashboard and route analytics: top 10 plus Other, Direct, Not recorded, and a "since <date>" note. In-app slugs get labels and bundled icons, with no third-party requests. Verify on the local stack with seeded clicks from 12 sources and some pre-launch clicks.
- [ ] 8.2 Add the Variants section to route analytics, only for routes with conditional routing. It labels each key with its branch's destination from the route's policy, `_default` with the route's destination, and unknown keys as "Removed branch", and it adds conversions and rate when the workspace tracks conversions. Verify on the local stack with a `rnd` split route and a plain route.

## 9. End-to-end check

- [ ] 9.1 On the local stack, send clicks with and without a Referer, from an Instagram user agent, and through a `rnd` split route, then attribute a conversion to one variant. Verify that the dashboard's sources, variants, per-variant conversion rate, visitors and heatmap match the clicks sent.
- [x] 9.2 Check rollout order with mixed versions: run the new aggregator against the old router. Verify that the clicks it stores show as not recorded, not as direct or default.

## Workflow follow-up

- Archive the change once implemented and reviewed (`/openspec-archive-change`).
