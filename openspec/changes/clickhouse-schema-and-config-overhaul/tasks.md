# Tasks

## 1. Server configuration and storage (design D7, D8, D9)

- [ ] 1.1 Add `redirect/clickhouse/config.d/tuning.xml` (memory limit via env substitution, caches, `max_concurrent_queries`, system-log TTLs and removals, native TCP port removed). Verify: on the local stack, `SELECT name, value FROM system.server_settings WHERE name IN ('mark_cache_size','max_server_memory_usage','tcp_port')` shows the configured values and `SHOW TABLES FROM system LIKE 'trace_log'` returns nothing after a query.
- [ ] 1.2 Rewrite `redirect/clickhouse/config.d/storage.xml` to define policy `tiered` with volumes `hot` (default disk) and `cold` (local `cold_local` disk), with no MinIO. Verify: `SELECT policy_name, volume_name, disks FROM system.storage_policies WHERE policy_name = 'tiered'` lists both volumes.
- [ ] 1.3 Update `redirect/docker-compose.yml`: pin the ClickHouse LTS patch tag, mount `tuning.xml`, set `mem_limit`, and drop ClickHouse's dependency on MinIO. Verify: `docker compose up clickhouse` becomes healthy and `SELECT version()` matches the pinned tag.
- [ ] 1.4 Hetzner: replace `infra/hetzner/clickhouse/storage.xml.template` with policy `tiered` (hot local, cold = 10 GiB `cache` disk over the S3 disk). Add `tuning.xml`. In `docker-compose.data.yml`, pin the tag, set `mem_limit`, publish only `${DATA_NODE_IP}:8123:8123`, and remove `9000`. Verify: `docker compose -f docker-compose.data.yml config` renders, and the rendered `storage.xml` contains the `cache` disk.
- [ ] 1.5 Hetzner budget: replace `infra/hetzner-budget/clickhouse/storage.xml.template` with the local-only `tiered` policy, add `tuning.xml`, pin the tag, set `mem_limit`, and drop ClickHouse's S3 env vars and the `clickhouse` bucket from `minio-setup`. MinIO stays for route images. Verify: `docker compose config` renders and no ClickHouse setting references `minio`.
- [ ] 1.6 Update `infra/hetzner/README.md` and `infra/hetzner-budget/README.md` for the storage tiers, memory limits, the private-IP-only port and the pinned version. Verify: the README steps match the compose files.

## 2. Schema (design D1, D2, D3, D5)

- [ ] 2.1 Delete migrations `001`–`007` and add `001_click_stream.sql` with the D2 layout (partition, key, bloom-filter index on `id`, `LowCardinality`, codecs, `TTL ... TO VOLUME 'cold'` and 13-month delete, `ttl_only_drop_parts`). Verify: `apply_migrations.sh` succeeds on a fresh local stack and `SHOW CREATE TABLE click_stream` shows the key, index and TTL.
- [ ] 2.2 Add `002_click_views.sql` with the 7 `AggregatingMergeTree` target tables and their `TO` materialized views from the D3 table. Every grouped column goes in `ORDER BY`, counts are `SimpleAggregateFunction(sum, UInt64)` and distinct counts are `AggregateFunction(uniqCombined, ...)`. Verify: after inserting sample clicks, `SELECT count() FROM system.tables WHERE database = 'shortas' AND name LIKE 'clicks_%'` is 6, plus `trackable_clicks_daily`, and each has rows.
- [ ] 2.3 Add `003_conversions.sql`: `conversion_events` with minmax indexes on `toDate(occurred_at)` and `toDate(click_at)`, `conversion_pending` ordered by `(workspace_id, id)` with the 007 TTLs, `conversion_rejected`, and the `conversion_refunds` view. Verify: `cargo test -p click-aggregator-api conversion_stats_store` and `cargo test -p conversion-attributor` pass against the local stack.
- [ ] 2.4 Update `apply_migrations.sh` and `reset_clickhouse.sh` to send credentials as `X-ClickHouse-User` / `X-ClickHouse-Key` headers, and make `reset_clickhouse.sh` drop and recreate the `shortas` database. Verify: running reset then apply on a stack with old tables leaves only the new tables, and `ps`/shell traces show no password in a URL.

## 3. Click writer (design D6)

- [ ] 3.1 In `redirect/click-aggregator/src/lib.rs`, raise `MAX_BATCH` to 20,000 and `BATCH_TIME` to 2 s, and update the doc comments. Verify: the aggregator's existing tests pass, and on the local stack a click is visible in `click_stream` within 3 s of the redirect.
- [ ] 3.2 Run the `click-recording` burst check (50,000 redirects at about 9,000/s) against the new schema. Verify: `SELECT count() FROM click_stream` is 50,000 and `SELECT sum(total_clicks) FROM clicks_daily` matches.

## 4. Stats API (design D3, D4; specs `click-analytics`)

- [ ] 4.1 In `clickstream_store.rs`, move every query to bound HTTP parameters and remove `escape_sql_string`. Verify: unit tests assert the generated SQL contains `{workspace_id:String}`-style placeholders and no literal filter values.
- [ ] 4.2 Point the daily stats and route performance at `clicks_daily`, hourly stats and traffic type at `clicks_hourly`, and the other stats at their `clicks_*_daily` tables. Read distinct counts with `uniqCombinedMerge`. Verify: endpoint DTO fields are unchanged (existing DTO tests pass).
- [ ] 4.3 List raw clicks with `ORDER BY created DESC, id DESC`. Verify: a test inserts 120 clicks and checks pages of 50, 50 and 20, newest first, with a total of 120 (spec: Raw clicks are listed newest first).
- [ ] 4.4 Add integration tests against ClickHouse for the `click-analytics` scenarios:
  - totals over 50 batches, before and after `OPTIMIZE TABLE ... FINAL`
  - bot/human split
  - one IP over 7 days and over 20 batches has 1 unique IP
  - 100,000 distinct IPs within ±2%
  - browser versions and destinations stay separate after `OPTIMIZE ... FINAL`
  - workspace and multi-route filters

  Verify: `cargo test -p click-aggregator-api` passes.

## 5. Conversion attributor (design D2, D5)

- [ ] 5.1 Update `conversion-attributor` (`store.rs` and `store_tests.rs`) for the new column types and table names (`click_stream_daily_mv` → `clicks_daily`), keeping the `id IN ?` click lookup. Verify: `cargo test -p conversion-attributor` passes, including the click-lookup test (spec: Clicks can be found by click ID).
- [ ] 5.2 Confirm that the click lookup uses the bloom-filter index. Verify: `EXPLAIN indexes = 1 SELECT ... FROM click_stream WHERE id IN (...)` shows `idx_id` dropping granules on a table with at least 1M sample rows.

## 6. AWS module (design D9, D10)

- [ ] 6.1 In `infra/aws/terraform/modules/clickhouse/user_data.sh`:
  - install the pinned version
  - drop the inline `clicks` / `clicks_hourly` DDL and the 8 GiB / 5 GiB cache settings
  - write `tuning.xml` and a local-only `tiered` storage policy
  - restrict `default` to a new `allowed_cidr` variable in place of `::/0`

  Verify: `terraform validate` in each environment passes, and `bash -n user_data.sh` is clean.

## 7. Integration check

- [ ] 7.1 On a fresh local stack (`reset_clickhouse.sh`, then `apply_migrations.sh`), generate clicks through the router and open the dashboard's route detail and stats pages. Verify: every chart loads, its numbers match `SELECT count() FROM click_stream` for the same filters, and no ClickHouse query in `system.query_log` for those pages reads more than the matching rows of `click_stream` (`read_rows` check).

## Workflow follow-up

- Archive the change once implemented and reviewed, which adds `click-analytics` to `openspec/specs/`.
