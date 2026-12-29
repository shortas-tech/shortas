# Proposal

## Why

Outside AWS, clicks and conversions travel through one Fluvio server without copies: losing its disk loses every click not yet processed. Fluvio supports copies, but its last stable release is from July 2025, and in 2026 its repository shows mostly dependency updates. We also carry workarounds for it in `shortas-stream`. Hetzner is to be the first production environment, so the stream there must survive losing a server once there are three (stage 2 of `hetzner-cluster`).

## What Changes

- **A trial decides whether Fluvio is replaced** (see below). The code for NATS is written before it, after a short version passed, and Fluvio stays until the trial passes.
- **NATS JetStream becomes an event stream provider**, next to Kinesis, with three copies of each stream in production and one locally.
- **BREAKING** (Hetzner and local): Fluvio is removed, with its topics, its setup jobs, the `fluvio-cli` image and the workarounds. There is no production data to move.
- **One active reader per stream** also applies here: a second copy waits and takes over within a minute, as on Kinesis.
- **Readers report how far behind they are**, for alerts and scaling.

Not included: several readers sharing one stream, and any change to Kinesis.

## The trial

With three NATS servers, three copies and 600-byte messages, sending many at once. It runs twice:

1. **On the first AX42**, with all three NATS servers on it. This decides whether Fluvio is replaced. Three copies on one disk are slower than on three, so a rate that is just missed here isn't a failure yet.
2. **On three AX42**, one NATS server on each, before the first paying customer. The rate must be reached here, and the kill test turns off a whole server.

| Test | Passes if |
|---|---|
| 10,000 clicks per second for 10 minutes; one stream server is killed, then a reader | Every click is stored. Only clicks read just before a kill may be stored twice |
| Readers stopped for an hour at 10,000 clicks per second (about 22 GB per stream and copy) | The backlog is kept, and other services on the servers keep working |
| With that backlog, each NATS server restarted, then all three together | Memory stays under 2 GB, nothing is killed for using too much, no click is lost |
| Readers catch up at full speed | Same, and no click is skipped |

Also recorded: the highest rate reached, and how much the databases on the same servers slow down.

The rate of 10,000 is a proposal, five times the average planned for AWS. The expected peak of the first year isn't known yet and may lower it.

**If NATS fails**, the same trial runs with RabbitMQ Streams. RabbitMQ already runs here, so that is one system fewer, but clicks, link updates and notifications would then fail together. If both fail, the maintainer decides whether to launch on a single Fluvio server.

## Limits to start with

The trial confirms or changes these.

| Limit | Value | Why |
|---|---|---|
| Memory per server | 2 GB, with Go's soft limit (`GOMEMLIMIT`) at 1.5 GB | The soft limit cleans up earlier but isn't a hard cap |
| Subjects | A small fixed number, never one per link or visitor | Many subjects were reported to use much memory |
| Removing duplicates by message ID | Off, or a very short window | Remembered IDs use memory |
| Reading | Limited batches, and a cap on unconfirmed messages | Replays were reported to fill memory |
| Writing to disk | About every second | The default is two minutes. Before every confirmation, it manages only a few hundred messages per second |
| Stream size | A maximum per stream, with an alert before it is reached | A long backlog must not fill the databases' disk |

**Accepted loss:** if all three servers lose power together, up to about the last second of confirmed clicks can be lost.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `click-recording`: the stream is NATS or Kinesis instead of Fluvio or Kinesis. One active reader, surviving store outages, and repeating uncertain publishes no longer apply to Kinesis only. New: losing one stream server loses no click.

## Impact

- **`redirect/shortas-stream`**: a new source, producer and takeover between readers; Fluvio code removed.
- **`redirect/click-router`, `click-tracker`, `click-aggregator`, `conversion-attributor`**: settings, and Click Router's and Click Tracker's publishing.
- **Local stack, `infra/hetzner-budget`**: NATS instead of Fluvio. `infra/hetzner` is replaced by `hetzner-cluster`.
- **`.github/images.json`**: `fluvio-cli` removed.
- **Docs**: architecture, setup and deployment.
- **Needs** the first server of `hetzner-cluster` for the trial.

## Sources

[Jepsen on NATS 2.12.1](https://jepsen.io/analyses/nats-2.12.1), [NATS `sync_interval`](https://docs.nats.io/reference/config/jetstream/sync_interval), [out of memory at startup](https://github.com/nats-io/nats-server/issues/5929), [memory with many subjects and IDs](https://github.com/nats-io/nats-server/issues/8485), [RabbitMQ Streams](https://www.rabbitmq.com/docs/streams)
