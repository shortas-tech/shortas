# AWS settings

On AWS every backend service runs with `APP_RUN_MODE=aws`. In that mode a service reads two things:

1. `config/aws.toml` in its image, which is the same in every environment.
2. Environment variables, for everything that differs between environments: names, addresses and secrets.

It doesn't read `default.toml`, so a value meant for local development is never used. A service stops at startup if a variable listed as required here is missing or empty, and names it:

```
missing settings: set APP__AWS__DYNAMO__ROUTES_TABLE
```

Any other value in `aws.toml` can be changed the same way. `APP__SECTION__KEY` sets `key` in `[section]`.

## Every service

| Variable | Value |
|---|---|
| `APP_RUN_MODE` | `aws`. The images of all services but the Management API, Notification Worker and Billing Sync start with `-r production`, which wins over the variable, so their task definitions must replace the command with `-r aws`. |
| `LOKI_URL` | Set it, and leave it empty. That turns off sending logs to Loki; CloudWatch collects them from standard output. Unset, most services look for `http://loki:3100`. |
| `RUST_LOG` | Optional log level, such as `info`. The default is `warn` for most services. |
| `NO_COLOR` | Set it to `1`. Otherwise logs contain colour codes, which break searches in CloudWatch. |

When ECS stops a task, the service finishes what it is doing. Its log says `Shutting down`. These optional variables limit how long that takes, in seconds:

| Variable | Default | Limits |
|---|---|---|
| `APP__SHUTDOWN__ACCEPT_SECONDS` | `0` | How long new requests are still accepted. ECS takes a task out of the load balancer before it stops it, so leave it at 0. |
| `APP__SHUTDOWN__REQUEST_SECONDS` | `5` | How long open requests may take after that |
| `APP__SHUTDOWN__FINISH_SECONDS` | `4` | How long background work may take after that. Click Router publishes the clicks it still holds, and logs `Stopped before all clicks were published` with their number if it can't. |

Their sum must stay below the 30 seconds after which ECS kills the task. Services without requests, such as Notification Worker, use the last two together. For Cert Bot the variables start with `CERTBOT__`. Click Tracker, Click Aggregator and Conversion Attributor always take at most 8 seconds.

Don't set AWS access keys. Services use the role of their ECS task, and ECS provides the region. Addresses that start with `rediss://`, `amqps://` and `https://` are encrypted, and a server whose certificate isn't trusted is refused.

Names of tables, streams, buckets and queues are up to the environment. Tables need the keys and indexes in `infra/aws/terraform/modules/platform/stores.tf`.

## Click Router

Public redirects on ports 5800 (HTTP) and 4433 (HTTPS). Health (`/health`), readiness (`/ready`) and metrics (`/metrics`) are on `APP_METRICS_ADDR`, by default `0.0.0.0:9090`.

| Required | Value |
|---|---|
| `APP__AWS__DYNAMO__ROUTES_TABLE` | Routes and certificate challenges |
| `APP__AWS__DYNAMO__ENCRYPTION_TABLE` | Certificates |
| `APP__AWS__DYNAMO__USER_SETTINGS_TABLE` | User settings |
| `APP__AWS__DYNAMO__CONVERSIONS_TABLE` | Conversion definitions |
| `APP__EVENT_STREAM__KINESIS__HIT_STREAM` | Kinesis stream for raw clicks |
| `APP__EVENT_STREAM__KINESIS__CONVERSION_STREAM` | Kinesis stream for conversions |
| `APP__RABBITMQ__URI` | `amqps://user:password@host:5671/%2f` |
| `APP__REDIRECT__NOT_FOUND_URL` | `http://<pages>:5801/not-found?domain={}` |
| `APP__REDIRECT__INDEX_URL` | `http://<pages>:5801/index?domain={}` |
| `APP__REDIRECT__BLOCKED_URL` | `http://<pages>:5801/blocked?reason={}` |
| `APP__REDIRECT__QR_IMAGES_BASE_URL` | Address of the route images bucket |

Leave `APP__NETWORK__TRUSTED_PROXIES` unset. Visitors connect through a network load balancer that keeps their address, so any `X-Forwarded-For` was written by the visitor.

## Click Router API

Port 5810, health at `/public/health`, readiness at `/public/ready`.

| Required | Value |
|---|---|
| `APP__AWS__DYNAMO__ROUTES_TABLE` | The same tables as Click Router |
| `APP__AWS__DYNAMO__ENCRYPTION_TABLE` | |
| `APP__AWS__DYNAMO__USER_SETTINGS_TABLE` | |
| `APP__AWS__DYNAMO__CONVERSIONS_TABLE` | |
| `APP__RABBITMQ__URI` | `amqps://user:password@host:5671/%2f` |

## Click Tracker

Health and metrics on `METRICS_PORT`, by default 9093.

| Required | Value |
|---|---|
| `APP__EVENT_STREAM__KINESIS__HIT_STREAM` | Raw clicks, read |
| `APP__EVENT_STREAM__KINESIS__CLICK_STREAM` | Enriched clicks, written |
| `APP__EVENT_STREAM__KINESIS__POSITIONS_TABLE` | Positions and leases of stream readers |
| `APP__AWS__DYNAMO__USER_SETTINGS_TABLE` | User settings |
| `APP__REDIS__HOST` | `rediss://:password@host:6379` |
| `APP__RABBITMQ__URI` | `amqps://user:password@host:5671/%2f` |

## Click Aggregator

Health and metrics on `METRICS_PORT`, by default 9090.

| Required | Value |
|---|---|
| `APP__EVENT_STREAM__KINESIS__CLICK_STREAM` | Enriched clicks, read |
| `APP__EVENT_STREAM__KINESIS__POSITIONS_TABLE` | Positions and leases of stream readers |
| `APP__CLICKHOUSE__CLICK_STREAM_STORE__URL` | `http://host:8123` |
| `APP__CLICKHOUSE__CLICK_STREAM_STORE__USER` | |
| `APP__CLICKHOUSE__CLICK_STREAM_STORE__PASSWORD` | |

## Conversion Attributor

Health and metrics on `METRICS_PORT`, by default 9095.

| Required | Value |
|---|---|
| `APP__EVENT_STREAM__KINESIS__CONVERSION_STREAM` | Conversions, read |
| `APP__EVENT_STREAM__KINESIS__POSITIONS_TABLE` | Positions and leases of stream readers |
| `APP__CLICKHOUSE__URL` | `http://host:8123` |
| `APP__CLICKHOUSE__USER` | |
| `APP__CLICKHOUSE__PASSWORD` | |

## Click Aggregator API

Port 5820, health at `/public/health`, readiness at `/public/ready`.

| Required | Value |
|---|---|
| `APP__CLICKHOUSE__URL` | `http://host:8123` |
| `APP__CLICKHOUSE__USER` | |
| `APP__CLICKHOUSE__PASSWORD` | |

## Management API

Port 8080, health at `/health`, readiness at `/health/ready`, and the state of what it depends on at `/health/dependencies`.

| Required | Value |
|---|---|
| `APP__DATABASE__HOST` | PostgreSQL |
| `APP__DATABASE__USERNAME` | |
| `APP__DATABASE__PASSWORD` | Letters and digits only: it becomes part of an address |
| `APP__DATABASE__DATABASE` | |
| `APP__JWT__ISSUER` | `https://cognito-idp.<region>.amazonaws.com/<user pool ID>` |
| `APP__JWT__JWKS_URL` | The issuer followed by `/.well-known/jwks.json` |
| `APP__JWT__ALLOWED_CLIENTS` | IDs of the dashboard's and admin panel's app clients, separated by commas |
| `APP__JWT__USERINFO_URL` | `https://<user pool domain>/oauth2/userInfo` |
| `APP__CLICK_ROUTER__BASE_URL` | Click Router API, `http://host:5810` |
| `APP__CLICK_AGGREGATOR__BASE_URL` | Click Aggregator API, `http://host:5820` |
| `APP__DOMAIN_VERIFIER__BASE_URL` | Domain Verifier, `http://host:5830` |
| `APP__ROUTE_VERIFIER__BASE_URL` | Route Verifier, `http://host:5831` |
| `APP__DOMAIN_VERIFIER__TXT_SECRET` | Keys the TXT values of custom domains. Never change it. |
| `APP__ELASTICSEARCH__URL` | OpenSearch, `https://host` |
| `APP__MINIO__BUCKET` | S3 bucket for images and notification templates |
| `APP__RABBITMQ__URL` | `amqps://user:password@host:5671/%2f`. Ends in `URL`, not `URI`. |
| `APP__SHARED_DOMAINS__NAMES` | Domains every workspace can use, separated by commas |
| `APP__EMAIL__FROM_ADDRESS` | An address SES may send from |
| `APP__EMAIL__DASHBOARD_BASE_URL` | Public address of the dashboard |

To turn on paid plans, also set `APP__BILLING__POLAR__ACCESS_TOKEN`, `APP__BILLING__POLAR__WEBHOOK_SECRET`, `APP__BILLING__POLAR__SUCCESS_URL`, `APP__BILLING__POLAR__PRODUCTS__PRO` and `APP__BILLING__POLAR__PRODUCTS__AGENCY`. See [Paid plans](deployment.md#paid-plans) for the settings in Polar.

`APP__TERMS__VERSION` names the Terms that users must accept. Terraform sets it from `terms_version`: see [Terms and policies](deployment.md#terms-and-policies).

## Notification Worker

| Required | Value |
|---|---|
| `APP__DATABASE__HOST` | The Management API's database |
| `APP__DATABASE__USERNAME` | |
| `APP__DATABASE__PASSWORD` | |
| `APP__DATABASE__DATABASE` | |
| `APP__MINIO__BUCKET` | S3 bucket with the notification templates |
| `APP__RABBITMQ__URL` | `amqps://user:password@host:5671/%2f` |
| `APP__EMAIL__FROM_ADDRESS` | An address SES may send from |
| `APP__EMAIL__DASHBOARD_BASE_URL` | Public address of the dashboard |

## Billing Sync

| Required | Value |
|---|---|
| `APP__DATABASE__HOST` | The Management API's database |
| `APP__DATABASE__USERNAME` | |
| `APP__DATABASE__PASSWORD` | |
| `APP__DATABASE__DATABASE` | |

It also needs the Management API's `APP__BILLING__POLAR__*` variables. Without them it exits at once, which is not an error, so don't run it until paid plans are on.

## Cert Bot

Its variables start with `CERTBOT__` instead of `APP__`.

| Required | Value |
|---|---|
| `CERTBOT__ACME__DIRECTORY_URL` | `https://acme-v02.api.letsencrypt.org/directory`, or Let's Encrypt's staging address |
| `CERTBOT__ACME__ACCOUNT_EMAIL` | Contact address of the ACME account |
| `CERTBOT__CLICK_ROUTER_API__BASE_URL` | `http://host:5810` |
| `CERTBOT__AWS__DYNAMO__ORDERS_TABLE` | Certificate orders |
| `CERTBOT__RABBITMQ__URI` | `amqps://user:password@host:5671/%2f` |

The ACME account key is kept at `/etc/cert-bot/account.key`, which must outlive the task.

## Domain Verifier

Port 5830, health at `/public/health`, readiness at `/public/ready`.

| Required | Value |
|---|---|
| `APP__AWS__DYNAMO__DOMAINS_TABLE` | Domains to verify |
| `APP__RABBITMQ__URI` | `amqps://user:password@host:5671/%2f` |
| `APP__DNS__ALLOWED_IPV4` | Click Router's public addresses, separated by commas |

`APP__DNS__ALLOWED_IPV6` is optional, and so is `APP__DNS__TARGET_NAME`: the name customers point a CNAME at. All its addresses must be in the allowed lists. Terraform doesn't set it yet.

## Route Verifier

Port 5831, health at `/public/health`, readiness at `/public/ready`.

| Required | Value |
|---|---|
| `APP__AWS__DYNAMO__ROUTES_TABLE` | Links to check. Not Click Router's routes table. |
| `APP__RABBITMQ__URI` | `amqps://user:password@host:5671/%2f` |
| `APP__SAFE_BROWSING__BASE_URL` | Safe Browsing service, `http://host:5000` |

## Route Icon Worker

| Required | Value |
|---|---|
| `APP__RABBITMQ__URI` | `amqps://user:password@host:5671/%2f` |
| `APP__S3__BUCKET` | S3 bucket for route images |
