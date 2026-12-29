# Design

## Context

`shortas-stream` reads Fluvio and Kinesis behind one `Source` interface: read a batch, handle it, commit the position. Its Kinesis part also has a producer that batches, retries and flushes, and a lease that lets one process read at a time. Fluvio has neither, so Click Router and Click Tracker carry their own producers for it.

A short version of the trial passed on a development computer ([results](../../../trials/nats/README.md)). It decides nothing, but its findings shape this design.

## Goals / Non-Goals

**Goals:**
- NATS as a third provider next to Fluvio and Kinesis, with the same guarantees as Kinesis.
- The local stack runs on NATS, so that it is tested every day before production depends on it.
- Fluvio is removed only after the trial on the AX42 passes.

**Non-Goals:**
- Several readers sharing one stream.
- Installing NATS on the production servers, which belongs to `hetzner-cluster`.

## Decisions

**One producer for Kinesis and NATS.** Queueing, batching, retries, flushing and stopping don't depend on the stream service. Only sending a batch does, so NATS adds that part. A NATS batch is sent as single messages at once, and each has its own confirmation, so only what wasn't confirmed is sent again. Nothing is sent while the client isn't connected: it would keep such messages and send them later, next to their repetition.

**Readers keep their own position,** in a key-value bucket of NATS with as many copies as the streams. NATS consumers can remember a position themselves, but:
- confirming "everything up to here" also confirms what was given to a killed reader and never stored, which loses clicks;
- confirming each click alone means a replicated write per click.

Clicks are read with an ordered consumer, which keeps no state worth protecting. Its sequence numbers have no gaps, so a missing one means that the stream deleted clicks before they were read. The reader counts them and continues.

**Lease and position are one value.** NATS replaces a value only if it wasn't changed in between. Every commit is such a replacement and so also renews the lease, and a process that lost it can't move the position. If the answer to a replacement is lost, the reader looks whether the value is its own.

**A waiting process doesn't compare clocks.** It takes the lease once the value hasn't changed for 30 seconds by its own clock. The owner writes it at least every 10 seconds. The time covers the 5 to 9 seconds in which NATS chooses a new leader. A process that reconnects takes its own lease back at once. A reader that stops deliberately gives the lease back, so the next one starts at once. After a crash it takes 30 seconds.

**Services create missing streams.** They start in any order, and no setup job is needed as with Fluvio. A stream that exists is never changed: its limits belong to the operator. The settings give the number of copies, the size and the age to create it with.

**The oldest clicks are deleted when a stream is full.** Refusing new ones would lose clicks too, once Click Router's queue is full. The reader's lag is the warning, and it is reported like on Kinesis.

**A position remembers which stream it belongs to,** by its time of creation. If a stream was created again, reading starts at its beginning. If the same stream ends before the position, because all servers lost power, reading continues with the next click. The reader checks both when it connects and every 30 seconds.

**Click Router holds 100,000 clicks instead of 20,000.** That covers 10 seconds at 10,000 clicks a second. It takes about 100 MB when full and nothing otherwise.

**No removal of duplicates by ID.** It needs memory for every click of its time window, and only helps when a confirmation is lost.

**Conversions keep their time limit of 3 seconds.** While NATS chooses a leader, a report is answered with an error, as it was with Fluvio, and the sender has to repeat it.

**Provider names in settings:** `event_stream.provider` is `fluvio`, `nats` or `kinesis`. The default stays `fluvio` until Fluvio is removed. Then it becomes `nats`.

## Risks / Trade-offs

- [NATS fails the trial] → The NATS part of `shortas-stream` is dropped; the producer, the tests and the settings serve RabbitMQ Streams too.
- [Readers and Click Router get 5 to 9 seconds without confirmations when a server is lost] → Held clicks and retries. Redirects don't wait.
- [Two processes read at once if the owner stalls for 30 seconds and then continues] → Its next commit is refused. At most the batch it was storing is stored twice.
- [A crash delays reading by 30 seconds] → Clicks wait in the stream. Accepted, as on Kinesis.

## Results with the real services

Click Router, two copies of Click Tracker and of Click Aggregator, and three NATS servers with ClickHouse, on a development computer (2026-12-29). In each run the leading server was killed, then the active tracker and the active aggregator, Click Router was restarted, and all three servers were killed with a backlog.

| Clicks per second | Redirects answered | Lost | Stored twice | Without a leader | Second reader took over after | Slowest redirect |
|---|---|---|---|---|---|---|
| 5,000 | 307,737 | 0 | 0 | 5.3 s | 27 and 28 s | 32 ms |
| 8,000 | 493,691 | 0 | 0 | 6.5 s | 23 s | 24 ms |

While it was restarted, Click Router refused connections, as a single copy does. A click made before NATS was started was stored once it was there.

Click Tracker's memory grows with the number of cores when it catches up: 436 MB with 4, 1.2 GB with 20. `hetzner-cluster` has to leave room for that.

## Migration Plan

1. NATS is added; Fluvio stays the default outside the local stack. `infra/hetzner-budget` moves to NATS before the trial: it is a demo on one server, where neither keeps a second copy.
2. The full trial on the AX42.
3. If it passes, Fluvio, its settings, setup jobs and image are removed, and `nats` becomes the default. There is no production data to move.
