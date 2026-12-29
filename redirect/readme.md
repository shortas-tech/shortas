# redirect

The Rust workspace for the click path. Background workers live in [`workers/`](../workers). See [Architecture](../docs/develop/architecture.md) for how the services fit together.

| Crate | Role |
|---|---|
| `click-router` | Public redirect server; also serves QR codes and ACME challenges, and terminates TLS |
| `click-router-api` | Internal API for routes, certificates and user settings (MongoDB) |
| `click-tracker` | Enriches click events (geo, user agent, session) |
| `click-aggregator` | Writes enriched events to ClickHouse |
| `click-aggregator-api` | Internal analytics query API (ClickHouse) |
| `conversion-attributor` | Stores conversion events and attributes them to clicks (ClickHouse); runs apart from `click-aggregator` |
| `shortas-stream` | Library that reads and writes the event streams: NATS, Kinesis or Fluvio |
| `shortas-common` | Types shared with `api` (a member of the root workspace) |

`infra/pages/` is the nginx container for branded not-found and blocked pages. `monitoring/` holds the Prometheus, Grafana and Loki stack.

## Run

From the repository root:

```bash
make build            # or make build-<crate>
make test             # or make test-<crate>
make clippy fmt
make up               # start this directory's docker-compose.yml (click path + workers)
```

`make up` starts only this workspace's services and their databases. For the full stack, use `infra/custom` (see [Local setup](../docs/develop/setup.md)).

## Config

Each crate reads `config/default.toml`, then `config/<APP_RUN_MODE>.toml`, then `APP__SECTION__KEY` environment variables. Every service also honours:

| Variable | Purpose |
|---|---|
| `APP_RUN_MODE` | Config profile (`development`, `production`, …) |
| `RUST_LOG` | Log filter, `warn` in containers |
| `LOKI_URL` | Loki push endpoint; warnings and errors are shipped there |
