# Tasks

## 1. Cold-tier test (design D7, D9)

- [x] 1.1 Pin the ClickHouse LTS patch tag (25.4 or later). On a throwaway server with a local disk and a `plain_rewritable` S3 disk (MinIO is fine), create a table with policy `tiered` (hot local, cold `plain_rewritable`) and `TTL created + INTERVAL 1 MINUTE TO VOLUME 'cold'`. Insert rows and wait. Verify: `SELECT disk_name, count() FROM system.parts WHERE table = ... GROUP BY disk_name` shows parts on the cold disk.
- [x] 1.2 On that table run `ALTER TABLE ... ADD COLUMN`, `MODIFY TTL` and `DROP PARTITION` for a cold partition. Verify: each succeeds, and the new column reads with its default from cold parts.
- [x] 1.3 Start a `BACKUP` while a move runs, then start a fresh server with the same disk config, create the same table and re-attach the cold data from the bucket. Verify: the backup restores the same row count, and the re-attached cold partitions return their rows.
- [x] 1.4 Record the result in `design.md` D7: `s3_cold` is `plain_rewritable` if 1.1–1.3 all passed, otherwise a plain `type=s3` disk, with the failing check named. Verify: D7 states the choice and the version tested.

## 2. Server configuration and storage (design D7, D8, D9)

- [x] 2.1 Add `redirect/clickhouse/config.d/tuning.xml` (memory limit via env substitution, caches, `max_concurrent_queries`, system-log TTLs and removals, native TCP port published nowhere). Verify: on the local stack, `SELECT name, value FROM system.server_settings WHERE name IN ('mark_cache_size','max_server_memory_usage','tcp_port')` shows the configured values and `SHOW TABLES FROM system LIKE 'trace_log'` returns nothing after a query.
- [x] 2.2 Rewrite `redirect/clickhouse/config.d/storage.xml` to define policy `tiered` with volumes `hot` (default disk) and `cold` (local `cold_local` disk), with no MinIO. Verify: `SELECT policy_name, volume_name, disks FROM system.storage_policies WHERE policy_name = 'tiered'` lists both volumes.
- [ ] 2.3 Update `redirect/docker-compose.yml`: pin the ClickHouse LTS patch tag, mount `tuning.xml`, set `mem_limit`, and drop ClickHouse's dependency on MinIO. Verify: `docker compose up clickhouse` becomes healthy and `SELECT version()` matches the pinned tag.
- [x] 2.4 Hetzner: replace `infra/hetzner/clickhouse/storage.xml.template` with policy `tiered` (hot local, cold = 10 GiB `cache` disk over `s3_cold`, of the type chosen in 1.4, and `perform_ttl_move_on_insert = 0` on the cold volume). Add `tuning.xml`. In `docker-compose.data.yml`, pin the tag, move cold data to its own private bucket (`CH_COLD_BUCKET`), set `mem_limit`, publish only `${DATA_NODE_IP}:8123:8123`, and remove `9000`. Verify: `docker compose -f docker-compose.data.yml config` renders, and the rendered `storage.xml` contains the `cache` disk and an `s3_cold` disk of the type chosen in 1.4.
- [x] 2.5 Hetzner budget: replace `infra/hetzner-budget/clickhouse/storage.xml.template` (now a plain `storage.xml`) with the local-only `tiered` policy, add `tuning.xml`, pin the tag, set `mem_limit`, and drop ClickHouse's S3 env vars and the `clickhouse` bucket from `minio-setup`. MinIO stays for route images. Verify: `docker compose config` renders and no ClickHouse setting references `minio`.
- [x] 2.6 Update `infra/hetzner/README.md` and `infra/hetzner-budget/README.md` for the storage tiers, memory limits, the private-IP-only port and the pinned version. Verify: the README steps match the compose files.

## 3. Schema (design D1, D2, D3, D5)

- [ ] 3.1 Delete migrations `001`–`007` and add `001_click_stream.sql` with the D2 layout (partition, key, bloom-filter index on `id`, `LowCardinality`, codecs, `TTL ... TO VOLUME 'cold'` and 13-month delete, `ttl_only_drop_parts`). Verify: `apply_migrations.sh` succeeds on a fresh local stack and `SHOW CREATE TABLE click_stream` shows the key, index and TTL.
- [ ] 3.2 Add `002_click_views.sql` with the 7 `AggregatingMergeTree` target tables and their `TO` materialized views from the D3 table. Every grouped column goes in `ORDER BY`, counts are `SimpleAggregateFunction(sum, UInt64)` and distinct counts are `AggregateFunction(uniqCombined, ...)`. Verify: after inserting sample clicks, `SELECT count() FROM system.tables WHERE database = 'shortas' AND name LIKE 'clicks_%'` is 6, plus `trackable_clicks_daily`, and each has rows.
- [ ] 3.3 Add `003_conversions.sql`: `conversion_events` with minmax indexes on `toDate(occurred_at)` and `toDate(click_at)`, `conversion_pending` ordered by `(workspace_id, id)` with the 007 TTLs, `conversion_rejected`, and the `conversion_refunds` view. Verify: `cargo test -p click-aggregator-api conversion_stats_store` and `cargo test -p conversion-attributor` pass against the local stack.
- [ ] 3.4 Update `apply_migrations.sh` and `reset_clickhouse.sh` to send credentials as `X-ClickHouse-User` / `X-ClickHouse-Key` headers, and make `reset_clickhouse.sh` drop and recreate the `shortas` database. Verify: running reset then apply on a stack with old tables leaves only the new tables, and `ps`/shell traces show no password in a URL.

## 4. Click writer (design D6)

- [ ] 4.1 In `redirect/click-aggregator/src/lib.rs`, raise `MAX_BATCH` to 20,000 and `BATCH_TIME` to 2 s, and update the doc comments. Verify: the aggregator's existing tests pass, and on the local stack a click is visible in `click_stream` within 3 s of the redirect.
- [ ] 4.2 Run the `click-recording` burst check (50,000 redirects at about 9,000/s) against the new schema. Verify: `SELECT count() FROM click_stream` is 50,000 and `SELECT sum(total_clicks) FROM clicks_daily` matches.

## 5. Stats API (design D3, D4; specs `click-analytics`)

- [ ] 5.1 In `clickstream_store.rs`, move every query to bound HTTP parameters and remove `escape_sql_string`. Verify: unit tests assert the generated SQL contains `{workspace_id:String}`-style placeholders and no literal filter values.
- [ ] 5.2 Point the daily stats and route performance at `clicks_daily`, hourly stats and traffic type at `clicks_hourly`, and the other stats at their `clicks_*_daily` tables. Read distinct counts with `uniqCombinedMerge`. Verify: endpoint DTO fields are unchanged (existing DTO tests pass).
- [ ] 5.3 List raw clicks with `ORDER BY created DESC, id DESC`. Verify: a test inserts 120 clicks and checks pages of 50, 50 and 20, newest first, with a total of 120 (spec: Raw clicks are listed newest first).
- [ ] 5.4 Add integration tests against ClickHouse for the `click-analytics` scenarios:
  - totals over 50 batches, before and after `OPTIMIZE TABLE ... FINAL`
  - bot/human split
  - one IP over 7 days and over 20 batches has 1 unique IP
  - 100,000 distinct IPs within ±2%
  - browser versions and destinations stay separate after `OPTIMIZE ... FINAL`
  - workspace and multi-route filters

  Verify: `cargo test -p click-aggregator-api` passes.

## 6. Conversion attributor (design D2, D5)

- [ ] 6.1 Update `conversion-attributor` (`store.rs` and `store_tests.rs`) for the new column types and table names (`click_stream_daily_mv` → `clicks_daily`), keeping the `id IN ?` click lookup. Verify: `cargo test -p conversion-attributor` passes, including the click-lookup test (spec: Clicks can be found by click ID).
- [ ] 6.2 Confirm that the click lookup uses the bloom-filter index. Verify: `EXPLAIN indexes = 1 SELECT ... FROM click_stream WHERE id IN (...)` shows `idx_id` dropping granules on a table with at least 1M sample rows.

## 7. AWS module (design D9, D10)

- [ ] 7.1 In `infra/aws/terraform/modules/clickhouse/user_data.sh`:
  - install the pinned version
  - drop the inline `clicks` / `clicks_hourly` DDL and the 8 GiB / 5 GiB cache settings
  - write `tuning.xml` and a local-only `tiered` storage policy
  - restrict `default` to a new `allowed_cidr` variable in place of `::/0`

  Verify: `terraform validate` in each environment passes, and `bash -n user_data.sh` is clean.

## 8. Backups (design D11)

- [ ] 8.1 Add `redirect/click-aggregator-api/scripts/backup_clickhouse.sh`. It sends credentials in headers, runs `SYSTEM STOP MOVES`, makes a full backup on Sunday and otherwise an incremental with `base_backup` set to the latest backup, always runs `SYSTEM START MOVES`, and prunes chains older than 4 weeks. Verify: on the local stack against a MinIO bucket, two runs (forced full, then incremental) create two backups, the second much smaller, and `SELECT name, status FROM system.backups` shows `BACKUP_CREATED` for both.
- [ ] 8.2 Add `scripts/restore_clickhouse.sh`, which restores a backup chain into a target database (default `shortas_restore_check`) and compares row counts with `shortas` per table. Verify: on the local stack, restoring the incremental from 8.1 gives matching counts for every table.
- [ ] 8.3 Add a `clickhouse-backup` service (alpine with crond, nightly) to `infra/hetzner/docker-compose.data.yml` and `infra/hetzner-budget/docker-compose.yml`, targeting a separate Hetzner Object Storage bucket through new `CH_BACKUP_ENDPOINT`, `CH_BACKUP_BUCKET`, `CH_BACKUP_ACCESS_KEY` and `CH_BACKUP_SECRET_KEY` vars, never the budget stack's MinIO. Verify: `docker compose config` renders, and running the job once by hand (`docker compose run --rm clickhouse-backup /backup_clickhouse.sh`) writes a backup to that bucket.
- [ ] 8.4 Make the AWS `user_data.sh` cron incremental (weekly full, daily `base_backup`, pruning). Verify: `bash -n user_data.sh` is clean and the cron script names a `base_backup`.
- [ ] 8.5 Document backup, restore, the env vars and the restore check (run after each weekly full) in `infra/hetzner/README.md` and `infra/hetzner-budget/README.md`. Verify: following the README restore steps on the local stack restores into `shortas_restore_check` with matching counts.

## 9. Integration check

- [ ] 9.1 On a fresh local stack (`reset_clickhouse.sh`, then `apply_migrations.sh`), generate clicks through the router and open the dashboard's route detail and stats pages. Verify: every chart loads, its numbers match `SELECT count() FROM click_stream` for the same filters, and no ClickHouse query in `system.query_log` for those pages reads more than the matching rows of `click_stream` (`read_rows` check).

## Workflow follow-up

- Archive the change once implemented and reviewed, which adds `click-analytics` to `openspec/specs/`.
