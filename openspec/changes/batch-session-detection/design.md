# Design

## Context

`Tracker::handle` gets up to 1,000 clicks. It assigns them to 64 workers by link and address, so that one visitor's clicks stay in order. Each worker takes one click at a time through `Init → Location → Session → UserAgent → Aggregate`. `Session` is the only step that waits for the network: one Lua script per click, with a limit of 5 seconds. The script stores JSON under `sessions:{route}:{ip}`, which expires after 30 minutes. That expiry is the session window.

Link, address and time come from the stream, not from an earlier step, so sessions can be found for a whole batch first.

Measured on a development computer on 2026-12-29, with NATS, Redis on the same computer, and runs of about 3 seconds:

| Click Tracker | Clicks per second |
|---|---|
| 4 cores | 53,000 |
| 4 cores, clicks without an address (no session, no place) | 66,000 |
| 20 cores | 41,000 |
| 20 cores, clicks without an address | 78,000 |
| Redis stops answering | 12 |

And Redis alone, with 300,000 visitors:

| Stored as | Memory per visitor and link | Redis time per click |
|---|---|---|
| JSON, one call per click (today) | 227 bytes | 7.5 µs |
| Hash, one call per click | 219 bytes | 8.0 µs |
| Text, one call per click | 210 bytes | 7.2 µs |
| Text, one call per 1,000 clicks | 211 bytes | 4.5 µs |

## Goals / Non-Goals

**Goals:**
- One request to Redis per batch.
- Sessions that depend on the times of the clicks, not on when they are tracked.
- A Redis that hangs costs a fraction of a second now and then, not the statistics.

**Non-Goals:**
- Starting Click Tracker without Redis. It still stops with an error then, which shows a wrong address or certificate at once. So a tracker that restarts during a Redis outage waits for it, and clicks wait in the stream.
- Filling in missing sessions after an outage.

## Decisions

**Sessions are found before the clicks are split among workers.** `handle` collects link, address and time of the clicks that have both, and calls `SessionDetector::detect(&[Visit]) -> Vec<Option<Session>>` once. Each result goes into the click's `TrackingPipeContext`. The session module is removed, and its log line for debug links moves along. Workers no longer need one visitor's clicks together, so clicks are split evenly instead of by hash, and a very busy visitor no longer holds up one worker.

**One script call with all keys,** instead of a pipeline with one call per click. It takes 40% less of Redis's time. Clicks are handled in the order of the stream, and a batch is applied completely or not at all. The client also loads the script again by itself when a restarted Redis has forgotten it. It occupies Redis for about 5 ms per 1,000 clicks, which is fine because only Click Tracker uses it. It wouldn't work on a Redis Cluster that spreads keys over servers; neither Hetzner nor AWS uses one.

**The state is a text, `first last count`, under `session:{route}:{ip}`.** It is slightly smaller and faster than a hash. The script, per click:

```
no state, or click - last > window   → first = last = click, count = 1
click == first                       → unchanged, answer count 1
otherwise                            → count + 1, last = the later of last and click
```

The second rule makes a repeated first click start its session again. Without it, finding sessions before publishing would lose up to a whole batch of sessions in a crash. Two different clicks of a visitor in the same millisecond both count as a start, which is rare enough. A repeated click that isn't the first still raises `session_clicks` by one too many, as today.

**A session is kept for 1 hour.** The window no longer depends on it, but Redis has to remember a visitor for the window plus the time in which tracking may pause. Longer pauses are tolerated with more memory: at 2,000 clicks per second, all from different visitors, an hour takes at most 1.5 GB, and 30 minutes take 0.8 GB today. The earlier plan of 2 hours would have taken 3 GB.

**Half a second per batch, then a break.** After 3 failed batches in a row, Click Tracker doesn't ask Redis for 5 seconds, then tries with one batch. While Redis hangs, about one tenth of the time is spent waiting, which the tracker's speed easily makes up for. A longer break would leave more clicks without a session after Redis is back.

**Each try after a break uses a new connection.** If a server disappears without closing the connection, the old one can seem open for many minutes.

**Failing the batch instead would keep Sessions exact,** but all statistics would wait for Redis. Recorded clicks matter more.

**These numbers are constants,** not settings, until a deployment needs others.

**Metrics:** `tracker_sessions_total` with the outcome `found` or `unavailable`, and `tracker_session_store_paused` (1 during a break). `tracker_module_errors_total{module="session"}` is gone.

**The number of workers** (`pipeline.parallelism`) was chosen for waiting. Afterwards they only compute, so the default becomes the number of processors if measuring confirms it.

## Risks / Trade-offs

- [Half a second is too short after a hiccup] → The batch is recorded without sessions and counted. An alert on `unavailable` belongs to the deployment.
- [A request that timed out was applied after all] → First clicks in it have no session, although Redis has counted one. Same loss as an outage, and counted.
- [Redis needs up to twice the memory] → `hetzner-cluster` has to plan for it. When full, Redis on AWS drops the least recently used sessions; those visitors count as new.
- [A visitor who is active during the deploy starts one more session, because of the new key] → Accepted.

## Migration Plan

Deploy Click Tracker as usual. To go back, deploy the previous version: it uses the old keys, so active visitors start one more session.
