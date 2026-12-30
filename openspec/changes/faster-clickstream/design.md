# Design

## Context

See proposal.md for the reason. Facts that shape the approach:

- `click_stream` is sorted by workspace, route and time. A workspace's clicks are asked for by workspace and period. A route's are asked for by the **route alone**, because clicks from before it moved belong to another workspace. The old order serves that request better.
- Statistics come from summary tables filled by materialized views. Conversion Attributor finds clicks by ID.
- `apply_migrations.sh` runs every file at every deployment. The migrations are shared by the local stack, both Hetzner setups and AWS.

Measured with ClickHouse 26.8, the 2 GB memory limit of the budget server, and the same 10 million made-up clicks over 30 days in the old and the new table, nearly all in one workspace. Times are for the newest 100 clicks. "Old" includes the count. "One query" is the new table without steps, and "steps" is the finished Click Aggregator API. Where there are two times, the first is right after loading and the second after ClickHouse merged its parts.

| Request | Old | One query | Steps |
|---|---|---|---|
| Busy workspace, 24 hours | 56 / 500 ms | 37 / 11 ms | 39 / 12 ms |
| Busy workspace, 7 days | 174 / 452 ms | 193 / 63 ms | 41 / 12 ms |
| Busy workspace, 30 days | 340 / 330 ms | 557 / 133 ms | 45 / 13 ms |
| Workspace with 40 clicks, 30 days | 17 / 11 ms | 56 / 16 ms | 84 / 31 ms |
| Popular route, 24 hours | 26 / 20 ms | 41 / 35 ms | 44 / 36 ms |
| Popular route, 30 days | 213 / 223 ms | 856 / 956 ms | 37 / 35 ms |
| Route with 30 clicks, 30 days | 21 / 13 ms | 87 / 89 ms | 115 / 103 ms |
| Route with 350 clicks, 30 days (merged) | 11 ms | 463 ms | 671 ms |
| Route with 1,000 clicks, 30 days (merged) | 13 ms | 755 ms | 313 ms |

Finding one click by its ID takes 10 ms.

## Goals / Non-Goals

**Goals:** the three migration files describe the tables as they are, with nothing patched later in the same run.

**Non-Goals:**
- Moving data from an older database
- Changing how statistics are counted, or removing clicks that a crash stored twice
- Fast lists for a rarely clicked route in a very busy workspace. Only the public API asks for one route, and it takes up to about 0.7 seconds. A copy sorted by route can be added later without rebuilding the table

## Decisions

### Clicks sorted by workspace and time
`ORDER BY (workspace_id, created)`, with a bloom filter index on `route_id` next to the one on `id`.

*Alternative:* keep the order and add a second copy sorted by time. It doubles the disk space, and ClickHouse didn't use it for 30 days until parts were merged.

### The newest clicks are searched in steps
The Click Aggregator API looks for a page of clicks in the last day of the period, then in its last 7 days, then in all of it. It stops at the first step that fills the page, because older clicks can't change it. The result is the same as with one query.

Without steps, 30 days were slower than before in some cases: ClickHouse read millions of clicks from all weeks although the last day had enough. For a route alone it can't use the sort order and read all 10 million. ClickHouse's settings for reading in order didn't change that.

The price is up to two more queries when there are few clicks.

*Alternative:* offer only 7 days on the page. That takes older clicks away from small workspaces, for which 30 days are fast anyway.

### Route IDs compressed with ZSTD
In the new order, equal route IDs no longer lie next to each other. For 2 million clicks:

| Column type | 3,000 routes | 200,000 routes |
|---|---|---|
| `String` | 58.7 MB | 68.8 MB |
| `String CODEC(ZSTD(1))` | 20.2 MB | 35.8 MB |
| `LowCardinality(String)` | 4.1 MB | 71.8 MB |
| `UUID` | 24.6 MB | 30.6 MB |

ZSTD is good in both cases and changes nothing for the services. `LowCardinality` gets worse with many routes, and `UUID` changes the format services write and read. `owner_id` and `creator_id` get ZSTD for the same reason.

### Weekly partitions and 6 months
ClickHouse deletes expired clicks by dropping whole parts (`ttl_only_drop_parts`), which costs almost nothing. With monthly partitions a click could stay a month too long. `PARTITION BY toMonday(created)` makes that a week, plus a few hours until ClickHouse checks. The spec and the policies allow two weeks.

That is about 28 partitions, which is few. It also lets clicks move to the cold volume sooner after 30 days.

*Alternative:* delete rows one by one. ClickHouse would rewrite large parts again and again, on Hetzner from Object Storage.

A conversion can follow its click by at most 90 days, so attribution isn't affected.

### Three files
| File | Holds |
|---|---|
| `001_click_stream.sql` | single clicks, with the columns for source and variant |
| `002_click_stats.sql` | all summary tables and their views |
| `003_conversions.sql` | conversion tables and the refunds view |

- **Refunds view defined once.** Today 003 puts back a version without `original_variant`, and 004 replaces it moments later. Statistics by variant fail in between, at every deployment.
- **One table for trackable clicks.** `trackable_clicks_daily` gets `variant` in its key and replaces `trackable_clicks_variant_daily`, which exists only because a key can't be extended later. Variant statistics leave out `''` and `_unrecorded`, as the second table did.
- **No `location` in `clicks_geo_daily`.** It is always `_unknown`. The API's field stays and is empty.
- **UTC everywhere.** `created`, `session_first`, `hour` and the queries' time parameters name `'UTC'`, as the conversion tables do. Today they follow the server's setting.
- **`_unrecorded` stays** as the default for source and variant, because the services can still send clicks without them.

The summary tables keep their order. Filtering 2.7 million daily rows by route alone took 3 ms, and an index on the route made no difference.

### An older database is refused
`apply_migrations.sh` already compares the sorting key of `click_stream` and names the reset script. It now expects the new key. All tables change together, so this one check is enough.

### No count
The Click Aggregator API's list drops `total` and `has_more`, and the Management API's client stops reading them. Until now each request ran a second query for them.

### Updating the page
A timer starts after each answer instead of running every 5 seconds. Each load has a number, and only the newest may change the page. `visibilitychange` stops and starts the timer. An automatic update that fails changes nothing. The first load and the refresh button keep showing errors.

## Risks / Trade-offs

- [Someone runs the migrations on an older database] → They stop with an error before changing anything, and nothing is deleted without the reset script.
- [During an update, one service is new and the other old] → The old Management API requires fields that the new Click Aggregator API no longer sends, so the page shows no clicks until both are new. On one server that takes seconds. No click is lost.
- [New statistics can only be filled in for the last 6 months] → Accepted. Existing totals stay.
- [The agreement is part of the Terms] → If they are published by then, release a new version as described in `docs/operate/deployment.md`.

## Migration Plan

1. Release all services together.
2. New environment: nothing to do. Older database: stop the services that write clicks and conversions, run `reset_clickhouse.sh`, deploy, and start a new chain of backups with `BACKUP_FULL=1`.
3. Going back means resetting again with the older version, because each version refuses the other's tables.
