# click-aggregator-api

An internal analytics API over ClickHouse. It serves clickstream statistics (daily and hourly, geography, devices, browsers, traffic types, top routes and destinations), and conversion event logs. The Management API proxies it for the dashboard, and it has no authentication of its own.

## Run

```bash
make build-click-aggregator-api
make test-click-aggregator-api
```

It listens on 5820 (the `production` profile; `server.port`). Endpoints are under `/v1`, documented at `/swagger-ui`.

## Migrations

The ClickHouse schema lives in `migrations/`. Compose applies it automatically. To apply it by hand:

```bash
bash scripts/apply_migrations.sh      # CLICKHOUSE_HOST etc. override the defaults
```

**With several copies of ClickHouse,** set `CLICKHOUSE_REPLICATED=1` and run it once for each copy. The servers need ClickHouse Keeper and the macros `{shard}` and `{replica}`. Every copy then holds all the data, and an insert that is repeated within an hour is stored once, on whichever copy. Set it from the start: an existing database can't be converted. In a migration, write `) ENGINE = ...MergeTree` at the start of a line; the script refuses to finish otherwise.
