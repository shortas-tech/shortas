---
title: Architecture
permalink: /architecture/
---

# Architecture

Shortas splits into two halves that share little at runtime:

- The **click path** answers short-link requests as fast as possible and records each click.
- The **management path** is what users interact with through the dashboard: creating links, adding domains, reading analytics.

Every backend service is Rust (Salvo / Tokio). The two frontends are React.

```
                 visitor                                   user
                    |                                        |
                    v                                        v
  +-----------------------------+              +-------------------------+
  |        Click Router         |              |     Dashboard (React)   |
  |  redirect / QR / TLS / ACME |              +------------+------------+
  +--------------+--------------+                           |
                 | click event                              v
                 v  (Fluvio)                   +-------------------------+
  +-----------------------------+              |      Management API     |
  |        Click Tracker        |              |  Postgres, Elasticsearch|
  |   geo, user agent, session  |              +-----+-------------+-----+
  +--------------+--------------+                    |             |
                 v  (Fluvio)                         v             v
  +-----------------------------+          +----------------+ +---------------------+
  |      Click Aggregator       |--------->|  ClickHouse    | | Click Router API    |
  +-----------------------------+          |  (analytics)   | | (routes in MongoDB) |
                                           +--------^-------+ +---------------------+
                                                    |
                                           Click Aggregator API
```

## The journey of a click

[![Diagram of a click's path from the short link, through the event streams and ClickHouse, to the dashboard charts](/architecture/click-journey.png){: style="max-width: 100%; height: auto"}](/architecture/click-journey.html)

[Open the interactive diagram](/architecture/click-journey.html) to follow the write path or the read path, and to see which summary table feeds each chart. The rest of this page describes the steps in detail. For the networks and services on AWS, see the [AWS diagram](/deployment/#aws).

## Click path

**Click Router** is the public entry point. For each request it:

1. Looks up the route by domain and path. Routes live in MongoDB (DynamoDB on AWS), with an in-memory cache in front.
2. Evaluates any conditional rules (country, device, browser, OS, language) to pick a destination.
3. Responds with a redirect or a QR code. If the link is paused, blocked or missing, it shows a branded page from the small `pages` nginx service.
4. Publishes a raw click event to the event stream (the Fluvio topic `hit-stream-main`).

**Click Tracker** consumes those events and enriches them with the visitor's country and city ([OpenGeoIP](https://github.com/opengeoip/databases)), parsed user agent, and a Redis-backed session. It publishes the results to `click-aggs-main`.

**Click Aggregator** stores the enriched events in ClickHouse, one INSERT per batch.

### Click delivery

Each environment carries clicks and conversions over one stream service: Fluvio locally and on Hetzner, Kinesis on AWS. `event_stream.provider` chooses it, and Fluvio is the default. Delivery works the same on both, except where noted.

- Click Router never makes a redirect wait for the stream. It queues up to 20,000 clicks per instance while the stream is unavailable, and publishes them in batches of up to 512 KiB (Fluvio), or 500 records or 4 MB (Kinesis).
- Click Tracker and Click Aggregator read through the shared `shortas-stream` crate. It reads batches of up to 1,000 records or 500 ms (Tracker), or 20,000 records or 2 s (Aggregator), and commits a batch's stream position only after the batch is published (Tracker) or stored (Aggregator).
  - A failed publish or insert is retried, and the batch is not committed until it succeeds.
  - A record that can't be read is counted and skipped.
  - A stream error reconnects from the committed position.
  - Records the Fluvio stream skips while reading a backlog are read again.
- On Kinesis, one instance of a reader reads all shards of a stream. It holds a lease in the `stream-positions` table in DynamoDB, next to the position of each shard. Other instances wait.
  - A stopped reader releases the lease, so the next one starts at once. After a crash the lease expires in 30 seconds.
  - A reader that stalled and lost the lease can't commit, and stops reading.
  - One visitor's clicks on a link share a shard. When a stream is split or merged, a new shard is read only after the ones it came from are finished, so those clicks stay in order.
  - Records Kinesis refuses, or doesn't confirm, are sent again. A click whose confirmation was lost is stored twice.
- On a deploy (SIGTERM), each reader finishes and commits its current batch before exiting, so no click is lost or repeated. A crash can store up to one batch twice per reader, because ClickHouse's views sum clicks as they are inserted.
- A click is stored with the time the visitor clicked, even when an outage delays it, so it lands in the right place in the stats.
- Each process exits when any of its tasks stops, and Docker restarts it.

| Service | Metrics port | Delivery metrics |
|---|---|---|
| Click Router | 9092 | `clicks_dropped_total`: clicks dropped because the queue was full. On Kinesis also `clicks_publish_retries_total` and `conversions_publish_retries_total` |
| Click Tracker | 9093 (not published locally) | `tracker_clicks_total{outcome="published"\|"ignored"\|"unreadable"\|"too_large"}`, `tracker_publish_retries_total`, `tracker_module_errors_total{module}` (listed after the first failure), `tracker_stream_skipped_total`, `tracker_unreadable_total`, `tracker_stream_errors_total` |
| Click Aggregator | 9090 | `aggregator_clicks_processed_total`, `aggregator_insert_retries_total`, `aggregator_stream_skipped_total`, `aggregator_unreadable_total`, `aggregator_stream_errors_total` |
| Conversion Attributor | 9095 | `conversion_stream_skipped_total`, `conversion_unreadable_total`, `conversion_stream_errors_total`, with its own metrics |

Every reader also has `<prefix>_stream_active`, which is 1 while that instance reads the stream. On Kinesis, `<prefix>_stream_lag_seconds` is the age of the oldest record not handled yet. The prefixes are `tracker`, `aggregator` and `conversion`.

**Conversion Attributor** consumes the conversion events Click Router publishes to `conversion-stream-main` and stores them in ClickHouse. It attributes each event to the click it names by reading the clicks Click Aggregator stored, and keeps trying for events that arrive before their click. It runs as its own process, so it can crash, restart or be deployed without affecting click aggregation.

When a route changes, Click Router API publishes a cache-invalidation message on RabbitMQ, and every Click Router instance drops its cached copy.

## Management path

**Management API** is the only backend the dashboard talks to. It owns workspaces, members and invitations, domains, and the user's view of their routes (PostgreSQL, with Elasticsearch for route search). It forwards route writes to **Click Router API**, which stores them in MongoDB, and analytics queries to **Click Aggregator API**, which reads ClickHouse. Authentication is via OIDC JWTs from Keycloak locally, or Cognito on AWS.

The two internal APIs aren't authenticated and must stay on the private network.

## Background workers

| Worker | Does |
|---|---|
| Route Verifier | Checks every web destination of a route, main and conditional, against a local Google Safe Browsing mirror, and blocks the route if one is unsafe. Checks wait while the threat lists are not ready. |
| Route Icon Worker | Fetches destination favicons into object storage for the dashboard. |
| Domain Verifier | Confirms ownership of custom domains through a DNS TXT record. |
| Cert Bot | Issues and renews Let's Encrypt certificates for verified domains. |
| Notification Worker | Renders and delivers in-app and email notifications. |

Workers talk to each other through RabbitMQ events such as `domain.state.changed` and `route.status.changed`, never by direct calls.

## Custom domains and TLS

```
 add domain --> Domain Verifier --(TXT ok)--> domain.state.changed
                                                      |
                                                      v
                                    Cert Bot --ACME HTTP-01--> Let's Encrypt
                                       |   (challenge answered by Click Router)
                                       v
                          certificate stored in MongoDB
                                       |
                                       v
                Click Router loads it on the TLS handshake (cached)
```

### Domain verification

A custom domain is verified when it has a TXT record at `_shortas-domain-challenge.<domain>` holding its challenge value, and an A record (and AAAA, if IPv6 is configured) pointing at one of the service's addresses. Domain Verifier rechecks these regularly and publishes every result on `domain.state.changed`.

The Management API computes the challenge value once, when the domain is added: `shortas-verify=` followed by 32 hex characters of HMAC-SHA256 over `<domain>:<owner email>`, keyed with `domain_verifier.txt_secret` (`APP__DOMAIN_VERIFIER__TXT_SECRET`). It stores the value with the domain, sends it to Domain Verifier when it registers the domain, and the dashboard shows it. The email itself is not stored. Because the value depends on the name and email rather than on IDs, removing and re-adding a domain, or redeploying with empty databases, gives the same record as long as the secret stays the same.

Shared domains, offered to users without a custom domain, come only from the Management API's `shared_domains.names` setting; users cannot make a domain shared. They are created at startup, have no challenge value, and Domain Verifier marks them verified (reason `shared_domain`) without DNS checks, so Cert Bot issues their certificates.

### TLS

Click Router terminates TLS itself. It looks up the certificate for the requested server name and keeps it in a cache, so most handshakes need no network call. Names without a usable certificate get a fallback: the files in `tls.fallback_cert_path` and `tls.fallback_key_path`, or a self-signed certificate generated at startup when neither is set.

Click Router API announces stored, replaced and deleted certificates on the RabbitMQ exchange `cache.invalidation.certificates`, and routers drop their cached copy. Set `tls.sni_enabled = false` to serve only the fallback.

On AWS the load balancer in front of Click Router passes TCP through, so this works the same way there.

## Notifications

When an action needs to notify someone (currently a workspace invitation), the Management API writes an event to its outbox in the same transaction. The outbox publishes it to RabbitMQ. Notification Worker then renders Handlebars templates from object storage and delivers the result in-app (PostgreSQL), by email, or both. Failed deliveries are retried with a delay and then dead-lettered.

Templates live in the repo under `workers/notification-templates/` and are synced to object storage on deploy. See [Development](/development/#notification-templates).

## Data stores

| Store | On AWS | Holds |
|---|---|---|
| MongoDB | DynamoDB | Routes, user settings, TLS certificates |
| PostgreSQL | Aurora PostgreSQL | Workspaces, users, domains, notifications |
| ClickHouse | ClickHouse on EC2 | Click events and analytics |
| Elasticsearch | OpenSearch | Route search index |
| Redis | ElastiCache | Visitor sessions |
| MinIO | S3 | Favicons, QR assets, notification templates, ClickHouse cold data |
| Fluvio | Kinesis | Click and conversion event streams |
| RabbitMQ | Amazon MQ | Cache invalidation, state-change events, notifications |

## Observability

The `redirect/` services ship warning and error logs to Loki. Click Router, Click Tracker, Click Aggregator and Conversion Attributor also expose Prometheus metrics. Grafana sits on top with provisioned dashboards. See `redirect/monitoring/` for the local setup.

On AWS, logs, metrics and alarms are in CloudWatch instead. The [AWS runbook](/deployment/aws-runbook/) says what to do when an alarm goes off.

## Tech stack

| Area | Technology |
|---|---|
| Services | Rust, Salvo, Tokio, SQLx |
| Frontends | React, TypeScript, Bootstrap |
| Streaming / messaging | Fluvio or Kinesis, RabbitMQ |
| Auth | Keycloak (local), Cognito (AWS) |
| Certificates | Let's Encrypt via `instant-acme` |
| Monitoring | Prometheus, Grafana, Loki |
