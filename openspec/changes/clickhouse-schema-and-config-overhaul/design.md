# Design

## Context

See proposal.md (Why) for the problems. The constraints that shape the approach:

- **Three services use ClickHouse, all over HTTP:**
  - `click-aggregator` writes `click_stream`.
  - `conversion-attributor` reads `click_stream` by `id IN ?` and reads and writes the `conversion_*` tables.
  - `click-aggregator-api` serves every stats endpoint. Its filters are `owner_id`, `workspace_id`, `route_id`, and a date or hour range.
- **No production data exists**, so the migrations can be replaced outright.
- **Hosts are small:**
  - Hetzner: ClickHouse shares a CCX23 data node (4 vCPU, 16 GB) with Mongo, two Postgres instances, Redis, Elasticsearch and RabbitMQ. App nodes reach it at `DATA_NODE_IP` over the private network.
  - Hetzner budget: everything runs on one VM.
- **Writes are sequential:** `click-aggregator` commits its stream position only after a batch is stored, one batch at a time. The `click-recording` spec requires bursts of about 9,000 clicks a second to be stored within a few seconds.

## Goals / Non-Goals

**Goals:**
- Stats that are correct by construction, whatever the batching and merges (see `specs/click-analytics`).
- Every query in `click-aggregator-api` and `conversion-attributor` uses a sort-key prefix.
- One migration set that runs unchanged in every environment; environments differ only in server config files.

**Non-Goals:**
- Replication, sharding or ClickHouse Keeper. A single node stays.
- Exactly-once storage after a crash. `click-recording` already allows duplicates of the last few seconds; insert deduplication tokens are a later change.
- Changing the `ip` column to an IP type, or any API field names or shapes.
- Dashboard changes.

## Decisions

### D1. Replace the migrations; don't add to them
Delete `001`–`007` and write a new set:
- `001_click_stream.sql`
- `002_click_views.sql`
- `003_conversions.sql`

`reset_clickhouse.sh` drops the `shortas` database, so local stacks restart clean.

*Alternative:* add `008+` migrations that drop and recreate tables. Rejected because it keeps dead history and the `003_drop_old_conversions` workaround for nothing.

### D2. `click_stream` layout
```
PARTITION BY toYYYYMM(created)
ORDER BY (workspace_id, route_id, created)
INDEX idx_id id TYPE bloom_filter(0.001) GRANULARITY 1
TTL created + INTERVAL 30 DAY TO VOLUME 'cold',
    created + INTERVAL 13 MONTH DELETE
SETTINGS storage_policy = 'tiered', ttl_only_drop_parts = 1
```
- **Low-cardinality columns:** `country`, `continent`, `os_family`, `user_agent_family`, `device_brand` and `device_family` become `LowCardinality(String)`.
- **Codecs:**
  - `created` and `session_first`: `CODEC(Delta, ZSTD)`
  - `dest`, `location`, version and model columns: `CODEC(ZSTD(3))`
- **Raw click list:**
  - ordered by `created DESC, id DESC`, so it reads in sort order when a route is given
  - the count uses the same filters
  - `owner_id` stays as an ordinary column; filtering on it alone scans
- **Alternatives for the click-ID lookup:**
  - A projection ordered by `id`: exact, but it doubles the bytes written for the widest table.
  - A separate `click_id -> (workspace_id, route_id, created)` table: an extra view and an extra join.

  The bloom filter costs almost nothing, and the attributor only looks up IDs that the router generated recently.

### D3. Stats views: explicit target tables, one engine
Each view is `CREATE TABLE <name> ... ENGINE = AggregatingMergeTree` plus `CREATE MATERIALIZED VIEW <name>_mv TO <name> AS SELECT ...`. Using `TO` tables instead of implicit `.inner` tables lets later changes alter or rebuild a table without touching its view.

Column types:
- **Counts:** `SimpleAggregateFunction(sum, UInt64)`. They read with plain `sum()`, so the count queries barely change.
- **Distinct counts:** `AggregateFunction(uniqCombined, ...)`, written with `uniqCombinedState` and read with `uniqCombinedMerge`.
- **Grouped columns:** every column the view groups by is in `ORDER BY`. The engine therefore never picks an arbitrary value, which fixes the collapsed breakdowns.

The 13 views become 7. Every key starts `workspace_id, route_id, owner_id`; a route belongs to one workspace and one owner, so `owner_id` adds no rows, but it keeps owner filters exact.

| Table | Rest of key | Counts | States | Serves |
|---|---|---|---|---|
| `clicks_hourly` | `hour, is_bot` | total, unique_visitors | ip | hourly stats, traffic type |
| `clicks_daily` | `date` | total, unique_visitors, bot, human | ip, country, device_family | daily stats, route performance |
| `clicks_destinations_daily` | `date, dest` | total, unique_visitors | – | top destinations |
| `clicks_geo_daily` | `date, country, continent, location` | total, unique_visitors | ip | geographic stats |
| `clicks_device_daily` | `date, device_family, os_family` | total, unique_visitors | – | device stats |
| `clicks_browser_daily` | `date, user_agent_family, user_agent_version` | total, unique_visitors | – | browser stats |
| `trackable_clicks_daily` | `date, country, device_family, os_family, user_agent_family` | clicks | – | conversion stats |

Notes on the table:
- Traffic type is `clicks_hourly` grouped by `is_bot`. Hourly stats sum both `is_bot` values; `uniqCombinedMerge` over both rows gives correct unique IPs.
- `trackable_clicks_daily` has no `owner_id` in its key. Its readers filter by workspace only.
- `geographic` and the dimension views keep their current filters (country, device family and user agent family not `_unknown`).
- `unique_sessions`, average and maximum session clicks, `routes_used` and `creator_id` are dropped. Nothing reads them.
- Partitioning:
  - daily tables: `PARTITION BY toYYYYMM(date)`
  - `clicks_hourly`: `PARTITION BY toYYYYMM(hour)`
- All 7 tables stay on local disk (default policy) with no TTL. They are small and read on every dashboard load.

*Alternative:* plain `uniqExact` states. Rejected (user decision): they store every distinct IP per row, so memory and disk grow with traffic. `uniqCombined` uses about 1% error and bounded state.

*Alternative:* keep `SummingMergeTree` and compute unique counts from raw `click_stream`. Rejected: that scans the raw table on every dashboard load.

### D4. Stats queries use bound parameters
`clickstream_store.rs` sends each query with ClickHouse's HTTP query parameters (`{workspace_id:String}` plus `param_workspace_id=...`), the way `conversion_stats_store.rs` already does. `escape_sql_string` goes away. Unique columns read as `uniqCombinedMerge(unique_ips)`. Route performance reads `clicks_daily`. Traffic type reads `clicks_hourly`.

### D5. Conversion tables
- **`conversion_events`:**
  - keeps `ORDER BY (workspace_id, conversion_id, dedupe_key)`, not partitioned (rows are replaced only within a partition)
  - adds `INDEX idx_occurred toDate(occurred_at) TYPE minmax` and the same for `click_at`, because stats filter by those periods under `FINAL`
- **`conversion_pending`:** `ORDER BY (workspace_id, id)`. The log reads it by workspace with `FINAL`. The attributor reads it unfiltered by workspace (`store.rs`), which is unchanged because it scans pending rows anyway.
- **`conversion_rejected`:** unchanged except `LowCardinality`.
- **`conversion_refunds`:** the parameterised view is recreated as is.
- **Storage:** all conversion tables use the default (local) policy. They are small and hot.

### D6. Batching instead of `async_insert`
`MAX_BATCH` goes from 1,000 to 20,000 and `BATCH_TIME` from 500 ms to 2 s. At 9,000 clicks a second, that is about one 18,000-row insert every 2 seconds. That's 7 view inserts every 2 s instead of 13 every 0.5 s, and still "within a few seconds".

*Alternative:* `async_insert=1, wait_for_async_insert=1`. Rejected: each insert would wait for the server's flush, and the storer is sequential, so throughput would fall to one flush window per batch. `wait_for_async_insert=0` would break commit-after-store.

### D7. One storage policy name, defined per environment
Migrations always say `storage_policy = 'tiered'` and `TO VOLUME 'cold'`. Each environment's `config.d/storage.xml` defines that policy:

```
 hetzner                    hetzner-budget / local dev
 +----------------------+   +----------------------+
 | tiered               |   | tiered               |
 |  hot : disk default  |   |  hot : disk default  |
 |  cold: s3_cache      |   |  cold: disk cold_local|
 |        -> s3 (bucket)|   |        /var/lib/ch/cold|
 +----------------------+   +----------------------+
```

- **Hetzner:** `s3_cache` is a `type=cache` disk, up to 10 GiB on the local volume, in front of the S3 disk. Old partitions that are read again stay local.
- **Hetzner budget and local dev:** `cold_local` is a second local directory, so the same migration runs everywhere. ClickHouse stops using MinIO. MinIO itself stays, because the API stores route images there; only the `clickhouse` bucket and ClickHouse's S3 settings go.
- **Alternatives:**
  - Env-specific migrations. Rejected: drift.
  - `move_factor` only, without a TTL move. Rejected: moves would depend on disk fill rather than age.

### D8. Shared server config: `config.d/tuning.xml`, the same file everywhere
- **Memory:**
  - `max_server_memory_usage` set per environment: 4 GiB Hetzner, 2 GiB budget, 2 GiB dev
  - compose `mem_limit` slightly above it
- **Caches:**
  - `mark_cache_size` 512 MiB
  - `index_mark_cache_size` 128 MiB
  - uncompressed cache off
- **Concurrency:** `max_concurrent_queries` 50. Background merge pool left at defaults for 4 vCPU.
- **System logs:**
  - `query_log`, `part_log`, `metric_log` and `error_log` get `TTL event_date + INTERVAL 7 DAY`
  - `trace_log`, `text_log`, `asynchronous_metric_log`, `opentelemetry_span_log`, `processors_profile_log`, `session_log` and `query_views_log` are removed with `remove="1"`
- **Ports:** native TCP (9000) is disabled with `<tcp_port remove="1"/>`; every client uses HTTP. In Hetzner compose, `8123` is published as `${DATA_NODE_IP}:8123:8123`. In the budget stack, it is not published at all.

### D9. Version pin
All compose files use `clickhouse/clickhouse-server:<LTS>` with an exact patch tag (the newest LTS at implementation time, e.g. `26.8.x`). The AWS `user_data.sh` installs the same version.

### D10. Credentials and the AWS module
- **Migration scripts:** `apply_migrations.sh` and `reset_clickhouse.sh` pass the user and password as `X-ClickHouse-User` / `X-ClickHouse-Key` headers, not URL query parameters.
- **AWS `user_data.sh`:**
  - drop the inline `shortas.clicks` and `clicks_hourly` DDL (migrations own the schema) and the 8 GiB / 5 GiB caches, and use `tuning.xml`
  - limit `default` to the VPC CIDR (a new `allowed_cidr` variable) instead of `::/0`

## Risks / Trade-offs

- **[`uniqCombined` is approximate]** Unique counts can be off by about 1%. The spec allows 2%, and the dashboards show no exactness promise.
- **[Bloom filter false positives]** A lookup may read a few extra granules. At 0.001 false-positive rate, the cost is negligible next to today's full scan.
- **[Owner-only filters scan]** Queries filtered by `owner_id` without a workspace can't use the key prefix. If the API still makes such calls, they should pass the workspace; see Open Questions.
- **[2 s batch window]** Clicks show up in stats up to about 2 s later than today. Still within `click-recording`'s "few seconds".
- **[Cold reads on Hetzner hit S3]** Queries over raw clicks older than 30 days go to object storage. The 10 GiB cache covers repeat reads; the dashboards mostly read the local aggregate tables.
- **[A smaller `mark_cache` could slow big scans]** It's tuned for this host size; raise it when ClickHouse gets its own node.

## Migration Plan

1. Merge with the new migrations and config.
2. In every environment with ClickHouse data (local stacks, any staging): stop the writers, run `reset_clickhouse.sh` (drops `shortas`), start ClickHouse on the new config, and run `apply_migrations.sh`.
3. For Hetzner, the old `clickhouse-data/` prefix in the bucket can be deleted.

Rollback is to check out the previous commit and reset again. There is no data to preserve.

## Open Questions

- Does any API caller filter click stats by `owner_id` alone? This only affects performance (D2, D3). If so, those calls should also pass the workspace.
- The exact LTS patch tag to pin, chosen at implementation time.
