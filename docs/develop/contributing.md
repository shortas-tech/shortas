# Contributing

Start the local stack first: see [Local setup](setup.md).

## Where things are

| Directory | What | Workspace |
|---|---|---|
| `redirect/click-router` | Answers short links, QR codes and conversions; handles TLS | redirect |
| `redirect/click-router-api` | Internal API for links, certificates and settings of the router | redirect |
| `redirect/click-tracker` | Adds place, device and session to clicks | redirect |
| `redirect/click-aggregator` | Stores clicks in ClickHouse | redirect |
| `redirect/click-aggregator-api` | Internal API for statistics; owns the ClickHouse tables | redirect |
| `redirect/conversion-attributor` | Stores conversions and connects them to clicks | redirect |
| `redirect/shortas-stream` | Library: reads and writes NATS, Kinesis and Fluvio | redirect |
| `redirect/shortas-common` | Library: types and AWS settings shared by both workspaces | root |
| `redirect/monitoring` | Prometheus, Loki and Grafana | |
| `redirect/infra/pages` | Pages for missing, paused and blocked links | |
| `api` | Management API, with the MCP server for AI assistants | root |
| `workers/billing-sync` | Compares subscriptions with Polar | root |
| `workers/cert-bot` | Gets certificates from Let's Encrypt | root |
| `workers/domain-verifier` | Checks the DNS records of domains | root |
| `workers/notification-worker` | Delivers notifications | root |
| `workers/notification-templates` | Texts of the notifications | |
| `workers/route-icon-worker` | Fetches icons of destinations | root |
| `workers/route-verifier` | Checks links with Safe Browsing | root |
| `ui/dashboard`, `ui/admin`, `ui/landing` | Web apps: dashboard, admin panel, landing page | npm, Node 26 |
| `ui/docs` | [Customer guide](../../ui/docs/README.md), released with the product | npm, Node 26 |
| `ui/brand` | The logo and the icons made from it | |
| `infra` | Local stack (`custom`), Hetzner and AWS | |
| `docs` | [Documentation](../README.md) | |
| `openspec` | What each feature must do (`specs`), and changes to it (`changes`) | |

"root" is the Cargo workspace in `Cargo.toml`, "redirect" the one in `redirect/Cargo.toml`. The `Makefile` finds the right one for you. How services work together is in [Architecture](architecture.md).

## Build and test

```bash
make build                 # everything in Rust
make test
make build-click-router    # one crate; also test-, release- and bench-
```

`make clippy` and `make fmt` also exist, but the code as a whole doesn't follow either of them yet. `make fmt` would rewrite many files that you didn't change, so format only your own: `rustfmt --edition 2021 <file>`.

The Rust version is pinned in two places, which must match: `rust-toolchain.toml`, which `rustup` follows on your machine and on GitHub, and `RUST_VERSION` in each Rust Dockerfile. Move to a new version only once its `slim` image is on [Docker Hub](https://hub.docker.com/_/rust/tags).

In `ui/dashboard`, `ui/admin` or `ui/landing`:

```bash
npm install
npm start
npm test
npm run build
```

On GitHub, a pull request runs the checks of the documentation and, if it touches them, of the Terraform files. Rust is built and tested only after a merge to `main`, so run `make test` before you open one.

## Run one service from source

Start the local stack, stop the service's container, and start the service in its own directory:

```bash
docker stop shortas-click-aggregator-api
cd redirect/click-aggregator-api
export APP_RUN_MODE=development APP__SERVER__PORT=5820 APP__CLICKHOUSE__URL=http://localhost:8123
cargo run          # http://localhost:5820/swagger-ui/
```

A service reads its settings in this order, and later ones win:

1. `config/default.toml`
2. `config/<APP_RUN_MODE>.toml`
3. `config/local.toml`, which isn't committed
4. environment variables: `APP__SECTION__KEY` sets `key` in `[section]`. Cert Bot uses `CERTBOT__` instead of `APP__`.

Without `APP_RUN_MODE`, the Management API, Notification Worker and Billing Sync run as `development`, and all others as `production`. The addresses in these files are often names inside Docker, such as `mongo`. Outside it, set them to `localhost` and the port from [Local setup](setup.md#addresses). In the mode `aws`, only `config/aws.toml` and environment variables count: see [AWS settings](../operate/aws-settings.md).

`make up`, `make down` and `make logs` start, stop and show only the click path, the workers and their databases.

## Geolocation databases

Click Router looks visitors up in OpenGeoIP's country database, and Click Tracker in its city database. Neither service starts without its file. The images include them; to run the services from source, download them once (needs Docker):

```bash
make geo-data
```

Both Dockerfiles pin the same release in `GEOIP_VERSION`, as `<release>@<image digest>`. They take it from our own copy of OpenGeoIP's images, because OpenGeoIP deletes all but its 30 newest releases. To move to a newer release:

1. Set `GEOIP_VERSION` in `redirect/click-tracker/Dockerfile` (image `ghcr.io/opengeoip/databases/city`) and `redirect/click-router/Dockerfile` (image `ghcr.io/opengeoip/databases/country`). `docker buildx imagetools inspect <image>:<release>` prints the digest.
2. Run `make geo-mirror` to copy both images to our registry. This publishes them, and needs `docker login ghcr.io` with permission to write packages.
3. Run `make geo-data` and commit the Dockerfiles.

To try a release before copying it, use OpenGeoIP's images directly: `make geo-data GEOIP_PREFIX=ghcr.io/opengeoip/databases/`, or `--build-arg GEOIP_PREFIX=ghcr.io/opengeoip/databases/` when building an image.

To put a service back on the GeoLite2 country file, which its image also includes, set `APP__GEO_IP__MMDB=./data/geo-ip/GeoLite2-Country.mmdb` and restart it. Clicks then have no city.

## AWS emulators

Services in the `aws` run mode use DynamoDB, Kinesis and OpenSearch, and reach Redis and RabbitMQ over TLS. To run and test that mode without an AWS account, start local stand-ins for them. They need about 1.5 GB of memory and don't touch the main local stack:

```bash
make aws-up      # make aws-down stops them and deletes their data
```

| Service | Address |
|---|---|
| DynamoDB | `http://localhost:8400` |
| Kinesis | `http://localhost:4568` |
| OpenSearch | `http://localhost:9210` |
| Redis | `rediss://:local@localhost:6390` |
| RabbitMQ | `amqps://local:local@localhost:5690/%2f` |

The AWS SDK needs a region and some credentials, whatever their values: `AWS_REGION=us-east-1 AWS_ACCESS_KEY_ID=local AWS_SECRET_ACCESS_KEY=local`. The certificates of Redis and RabbitMQ are signed by a CA made for you, which `make aws-up` copies to `infra/custom/aws-local-ca.crt`. Set `SSL_CERT_FILE` to its path to trust it. Point the services at the emulators with `AWS_ENDPOINT_URL_DYNAMODB` and `AWS_ENDPOINT_URL_KINESIS`; [AWS settings](../operate/aws-settings.md) lists the rest.

Tests that need an emulator are ignored by default. Run them with the same variables:

```bash
export AWS_REGION=us-east-1 AWS_ACCESS_KEY_ID=local AWS_SECRET_ACCESS_KEY=local
export TEST_DYNAMODB_URL=http://localhost:8400 TEST_SEARCH_URL=http://localhost:9210
cargo test --manifest-path redirect/Cargo.toml -p shortas-stream -- --ignored kinesis
cargo test --manifest-path redirect/Cargo.toml -p click-router-api -- --ignored dynamo
cargo test -p cert-bot -p domain-verifier -p route-verifier -- --ignored dynamo
cargo test -p api -- --ignored infrastructure::search
```

The tests of streams on NATS create streams of their own and need a server without data to keep:

```bash
docker run -d --rm --name nats-test -p 127.0.0.1:14222:4222 nats:2.15.4-alpine --jetstream
TEST_NATS_URL=nats://localhost:14222 cargo test --manifest-path redirect/Cargo.toml -p shortas-stream -- --ignored nats
docker stop nats-test
```

The tests of Click Tracker's sessions need a Redis without data to keep:

```bash
docker run -d --rm --name redis-test -p 127.0.0.1:16379:6379 redis:7.4-alpine
TEST_REDIS_URL=redis://localhost:16379 cargo test --manifest-path redirect/Cargo.toml -p click-tracker -- --ignored redis --skip tls
docker stop redis-test
```

Some tests of the verifiers need MongoDB. They create a database of their own and remove it afterwards:

```bash
TEST_MONGODB_URL=mongodb://localhost:27017 cargo test -p domain-verifier -p route-verifier -- --ignored mongo
```

## MCP server

The local stack serves the MCP server at `http://localhost:8090/mcp`, with sign-in through the local Keycloak. Claude.ai can't reach `localhost`, so connect with a client on your machine: Claude Code, Cursor, VS Code or the MCP Inspector.

```bash
claude mcp add --transport http shortas-local http://localhost:8090/mcp
npx @modelcontextprotocol/inspector     # then connect to http://localhost:8090/mcp over Streamable HTTP
```

Sign in as `testuser` / `testpassword` and open the dashboard once first, so the personal workspace exists. New users are on the Free plan, which doesn't include MCP. Give the test user access with a grant:

```bash
docker exec shortas-api-postgres psql -U shortas_user -d shortas_dev_db -c "
  INSERT INTO user_entitlement_grants (user_id, key, value, created_by)
  SELECT id, 'mcp', 'true', 'dev' FROM users WHERE email = 'testuser@shortas.dev'
  ON CONFLICT (user_id, key) DO UPDATE SET value = EXCLUDED.value"
```

Or move the user to the Pro plan through `admin/users/{user_id}/plan`, as a user with the `admin` realm role.

The tools live in `api/src/presentation/mcp/`: `server.rs` declares them, `tools.rs` implements them on top of the application services, and `read_tool_tests.rs` / `write_tool_tests.rs` run them end to end against mocks with `cargo test -p api mcp`.

## Notification templates

Each notification type is a directory under `workers/notification-templates/<id>/`:

| File | Purpose |
|---|---|
| `metadata.json` | `channels` (`email`, `in_app`) and the `required_context` keys |
| `email.subject.hbs`, `email.body.hbs` | Email subject and HTML body |
| `in_app.hbs` | Text shown in the dashboard's notification bell |

Templates are synced to object storage when the stack starts or deploys. Notification Worker loads them at runtime, so changing a template's wording needs no code change. A new notification type also needs the Management API to publish an event with that id.
