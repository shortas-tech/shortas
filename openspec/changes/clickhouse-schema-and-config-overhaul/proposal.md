# Proposal

## Why

The click analytics in ClickHouse report wrong numbers, and they will slow down as clicks grow.
- **Wrong numbers.** The stats views store unique counts, averages and maximums in `SummingMergeTree`, which adds them up on every merge. Breakdown columns that are not in a view's sort key (browser version, device model, OS version, destination) get collapsed to an arbitrary value.
- **Slow.** Every raw-click query except the attributor's lookup by click ID scans the whole table from object storage.

There is no production deployment yet, so the schema can be rewritten from scratch now, with no data to migrate.

## What Changes

- **BREAKING (schema):** replace ClickHouse migrations `001`–`007` with a clean new set. Local stacks are reset with `reset_clickhouse.sh`; there is no production data to keep.
- `click_stream`:
  - partitioned by month
  - sorted by `(workspace_id, route_id, created)`
  - a bloom-filter index on `id`, so the attributor's lookups by click ID stay cheap
  - `LowCardinality` for the dimension columns and codecs on the timestamps
  - raw clicks kept for 13 months
- Stats views:
  - Every column a view groups by is in its sort key.
  - Counts stay summed. Unique IPs, countries reached and device types are stored as aggregate states (`uniqCombined`), so they stay correct across hours, days and merges.
  - Session metrics no reader uses (`unique_sessions`, average and maximum session clicks) are dropped.
  - Views are keyed by workspace first, then route.
- Remove the four views nothing reads (`owner_workspace`, `realtime`, `session`, `recent_activity`). Fold `route_performance` into the daily view and `traffic_type` into the hourly view, which have the same keys. The 13 views become 7.
- Conversion tables:
  - `conversion_pending` sorted by `(workspace_id, id)`
  - `conversion_events` gets minmax indexes on `occurred_at` and `click_at`
- Stats API (`click-aggregator-api`):
  - reads aggregate states with `-Merge` functions
  - passes filters as bound query parameters instead of escaped strings
  - lists raw clicks newest first by `created`
- Click writer (`click-aggregator`): fewer, larger inserts, with a bigger batch and a longer batch window. Clicks are still stored within a few seconds.
- Server configuration:
  - Pin a ClickHouse LTS version in every environment.
  - Add a shared server configuration file: memory and cache limits sized to the host, TTLs on system log tables, unused system logs turned off.
  - Storage per environment:
    - Hetzner: new parts on local disk, data older than about 30 days moved to S3, with a cache in front of S3. The cold tier stores its metadata in S3 too (`s3_plain_rewritable`), so it survives losing the node, if a test on the pinned version shows it supports schema changes, TTL moves and re-attaching; otherwise it is a plain S3 disk.
    - Hetzner budget and local dev: local disk only; ClickHouse no longer uses MinIO.
- Backups: a nightly native `BACKUP` of the `shortas` database to an off-host S3 bucket in both Hetzner stacks (weekly full, daily incremental, 4 weeks kept), with a tested restore. AWS's existing daily backup becomes incremental too.
- Hardening:
  - Publish ClickHouse's HTTP port only on the Hetzner data node's private IP, and stop publishing the native port.
  - Move credentials out of URLs in the migration scripts.
  - On AWS, remove the stale schema and oversized caches from `user_data.sh` and restrict the `default` user's networks.

## Capabilities

### New Capabilities
- `click-analytics`: what the click statistics report and how accurate they are: totals, unique counts, breakdowns by dimension, filtering by workspace, route and period, and how long raw click history is kept.

### Modified Capabilities

None. `click-recording` keeps its requirements: clicks are still stored within a few seconds, exactly once, across restarts.

## Impact

- **Schema:** `redirect/click-aggregator-api/migrations/*` is replaced, and `scripts/apply_migrations.sh` and `scripts/reset_clickhouse.sh` are updated.
- **Readers:** `redirect/click-aggregator-api/src/adapters/clickhouse/clickstream_store.rs` (all stats queries), `conversion_stats_store.rs` and `conversion_log_store.rs` (table keys only).
- **Writers:** `redirect/click-aggregator/src/adapters/clickhouse/mod.rs` and `lib.rs` (insert settings and batching), and `redirect/conversion-attributor/src/store.rs` (click lookup, pending table key).
- **Infrastructure:**
  - `redirect/docker-compose.yml`, `redirect/clickhouse/config.d/*`
  - `infra/hetzner/docker-compose.data.yml`, `infra/hetzner/clickhouse/*`
  - `infra/hetzner-budget/docker-compose.yml`, `infra/hetzner-budget/clickhouse/*`
  - `infra/aws/terraform/modules/clickhouse/user_data.sh`
- **API:** the stats endpoints keep the same fields. Unique counts become approximate (about 1% error) but are no longer inflated.
- **No data migration.** Any environment with existing ClickHouse data is reset.
