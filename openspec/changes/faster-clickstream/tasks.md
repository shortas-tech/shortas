# Tasks

## 1. Migrations

- [x] 1.1 Write `001_click_stream.sql` with the new order, weekly partitions, 6 months, ZSTD on the IDs, the index on `route_id`, UTC, and the columns for source and variant. Verify on an empty ClickHouse that `SHOW CREATE TABLE` shows them
- [x] 1.2 Write `002_click_stats.sql` with all summary tables and views: `variant` in `trackable_clicks_daily`, no `trackable_clicks_variant_daily`, no `location` in `clicks_geo_daily`, UTC. Verify that the same 100,000 test clicks give the same totals as the old migrations in every table
- [x] 1.3 Fold the `variant` column and the final refunds view into `003_conversions.sql`, and delete 004, 005 and the old 002. Verify that comparing `system.columns` of an old and a new database shows only the differences listed in the design
- [x] 1.4 Let `apply_migrations.sh` expect the new sorting key. Verify that a second run changes nothing, that statistics by variant work throughout it, and that a database with the old tables is refused and unchanged
- [x] 1.5 Update the period in both Hetzner READMEs, and add the reset and the new chain of backups for older databases. Verify with `python3 .github/scripts/check-docs.py`

## 2. Services

- [x] 2.1 Click Aggregator API: list clicks without `total` and `has_more`, use UTC parameters, and read countries without `location` and variants from `trackable_clicks_daily`. Update the `click-analytics` tests, including 5 months listed and 7 months deleted with totals kept. Verify with `cargo test -p click-aggregator-api -- --include-ignored`
- [x] 2.2 Management API: stop reading `total` and `has_more`. Verify with a client test that an answer without them is read, and that the public list of clicks is unchanged
- [x] 2.3 Update the tests of Click Aggregator and Conversion Attributor to the new tables. Verify that both pass against the new database, with the ignored ones included

## 3. Clickstream page

- [x] 3.1 Load again 5 seconds after an answer, show only the newest request's answer, rest in a hidden tab, and keep the clicks when an update fails. Verify with a test for each scenario in the spec, then with the type check and lint
- [x] 3.2 Look at the page in a browser on the local stack: live, paused, hidden tab, and with the Click Aggregator API stopped. Verify in the network list that requests never overlap

## 4. Policies

- [x] 4.1 Change the period to 6 months, deleted at the latest two weeks later, in the privacy policy and the data processing agreement. If the Terms are published, release a new version. Verify that no `13 months` is left outside the archive, and that the landing page builds

## 5. The whole

- [x] 5.1 On an empty local stack, send clicks and a conversion with a refund through the real services. Verify that the list, statistics, variants and conversions agree with what was sent
- [x] 5.2 With 10 million clicks over 30 days in one workspace, measure the list for 24 hours and 30 days, a single route, and a click by its ID. Verify that the 24-hour list reads fewer than 1 million clicks, and write the times into the design
- [x] 5.3 Store clicks across the 6-month limit and let ClickHouse expire them. Verify that whole weeks disappear, that no click younger than 6 months is deleted, and that none older than 6 months and two weeks is left
- [x] 5.4 Back up and restore the new database with the existing scripts. Verify that all row counts match

## 6. Search in steps

- [x] 6.1 Click Aggregator API: look for a page of clicks in the last day, the last 7 days and then the whole period, and stop when the page is full. Verify with unit tests for the steps, and against ClickHouse with clicks spread over all of them
- [x] 6.2 Compare the old table, one query and the steps with the same 10 million clicks, before and after ClickHouse merges its parts. Verify that all lists are the same and that 30 days of the busy workspace read fewer than 1 million clicks, and correct the times in the design
