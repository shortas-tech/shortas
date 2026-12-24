# Design

## Context

- `redirect/shortas-stream` has a `Source` trait (`next`, `commit`, `reread`), but `run` always connects to Fluvio, and `Record.offset` is an `i64`. `read` uses `Sequence` to find skipped offsets, which assumes offsets without gaps.
- Producers are separate: `FluvioProducer` in Click Router (clicks and conversions) and `FluvioClickAggsRegistrar` in Click Tracker.
- Services choose DynamoDB when `APP_RUN_MODE` starts with `aws`. `click-tracker`, `click-aggregator`, `click-aggregator-api`, `conversion-attributor`, `api`, `notification-worker` and `billing-sync` have no `aws.toml`, so on AWS they use `default.toml`: the tracker would read `hit-stream-local`.
- The `redis` crate is built without TLS, while Terraform produces a `rediss://` address.
- ACME challenges are stored as routes with a `Challenge` policy, so they already work on DynamoDB. The `ChallengeStore` traits and stores in the router and router API are never built.

## Goals / Non-Goals

**Goals:**
- The same `Handler` code on both streams, so tracker, aggregator and attributor logic does not change.
- Everything can be checked locally against emulators, without an AWS account.

**Non-Goals:**
- Sharing shards between several active readers. One reader handles all shards of a stream.
- Exactly-once storage after a crash. The existing "one batch may repeat" rule stays.
- Changing the record formats.

## Decisions

### 1. Kinesis, not MSK or SQS

Kinesis has no brokers to run, uses IAM, and is reached through a VPC endpoint, so Click Router needs no extra port into the backend. MSK is closer to the current offsets, but adds a cluster and an open port. SQS has no replay and no ordering, which sessions depend on.

### 2. Positions become opaque text

`Record.offset: i64` becomes `position: String`. Handlers only log it. Skipped-record detection moves inside `FluvioSource`, because Kinesis sequence numbers have gaps by design. `Source` is reduced to `next` and `commit`, and `run` takes a stream configuration that builds the right source.

### 3. One reader for all shards

`KinesisSource` runs one polling task per open shard and merges them into one bounded channel. `commit` stores the last returned position of every shard touched by the batch.

- Polling: `GetRecords` every 250 ms per shard while idle, below the limit of five a second.
- An iterator expires after five minutes. When a handler is blocked for longer, such as during a ClickHouse outage, the reader asks for a new iterator from its last returned position. Expiry is not an error.
- After a split or merge, a child shard is read only once its parents are read to the end and committed. This keeps a visitor's clicks in order.
- With no stored position, reading starts at the oldest record.

*Alternative:* the Kinesis Client Library. It has no maintained Rust version, and its Java sidecar would add a second process to each reader.

### 4. A lease and positions in one DynamoDB table

Table `stream-positions`, key `reader` (`<stream>/<consumer>`) and sort key `item`: `lease`, or `shard#<id>`.

- The lease holds an owner ID, a counter that grows with each new owner, and an expiry of 30 seconds, renewed every 10.
- Each commit is a transaction: positions are written only if the lease still has this owner's counter. A stalled reader therefore cannot overwrite its successor's position.
- On SIGTERM the reader finishes its batch, commits, and releases the lease, so a deploy does not wait for the expiry.
- Transactions hold up to 100 items. A commit touching more shards is split into several transactions, each with its own check of the lease, so any number of shards works. If the lease is lost between two of them, the rest of the batch is read again, as after a crash.

*Alternative:* relying on ECS to run exactly one task. ECS can run two during a replacement or a network split, which would double clicks.

### 5. Partition keys

| Stream | Key | Why |
|---|---|---|
| Raw clicks | route ID and visitor IP, hashed | Keeps one visitor's clicks on a link in order, which session detection needs |
| Enriched clicks | click ID | Even spread; order does not matter |
| Conversions | click ID | Events of one click stay in order |

### 6. One Kinesis producer in `shortas-stream`

It collects up to 500 records or 4 MB, or waits 100 ms, then calls `PutRecords`. Refused records are sent again with growing delays, up to one second, so that a conversion waiting for its 3 s limit is served soon after an outage. It has the three behaviors callers use today: queue and forget (router clicks, with the existing 20,000 queue and drop counter), send and wait (conversions, 3 s limit), and register then flush (tracker).

Refused records are sent again after later ones, so order within a visitor can change during throttling. Session detection already tolerates out-of-order clicks.

### 7. One `aws` profile per service

`aws.toml` holds only values that are the same in every environment. Names and addresses come from environment variables. In AWS modes a service reads only `aws.toml` and the environment, not `default.toml`, so local defaults can't be used by accident. It then checks its required settings. `aws-dev.toml` files are deleted, along with table names that end in `-prod`.

The `mongodb` and `fluvio` sections become optional, so AWS profiles need no empty placeholders.

Cert Bot keeps its `CERTBOT__` prefix. Hetzner uses it, so the infrastructure must adapt, not the service.

### 8. Redis TLS with rustls

Use the crate's Tokio and rustls features, with the `ring` provider the workspace already uses. ElastiCache certificates chain to Amazon Trust Services, which public root lists include.

### 9. OpenSearch through the existing client

The Elasticsearch 8 client can send media types that OpenSearch refuses. Test against the OpenSearch version we deploy first. (Tested: the client works unchanged with OpenSearch 2.19 and the fallbacks were not needed.) If it fails, set plain JSON headers on the transport; if that is not enough, replace the client with a small `reqwest` one, since only index, delete and search are used. Responses are checked for error statuses, which today are ignored.

## Risks / Trade-offs

- [One reader limits throughput] → One process already handles all clicks on Hetzner. Lag is measured, and shard sharing can be added behind the same `Source` interface.
- [The reader is new code on the path that must not lose clicks] → Failure tests against emulators for kill, stall, split, expired iterator and partial refusal come before any service uses it.
- [Emulators differ from AWS] → `aws-deploy-and-operations` repeats the burst, kill and split checks in `dev`.
- [Removing local defaults could affect Hetzner] → Startup checks run only in AWS modes.

## Migration Plan

Nothing runs on AWS, so there is no data to move. On Hetzner this ships as a normal update with Fluvio as the default. To roll back, deploy the previous images.
