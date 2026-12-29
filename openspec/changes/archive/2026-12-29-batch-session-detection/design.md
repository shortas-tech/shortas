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
- No click that can make its batch repeat forever.
- One way of working for all modules, without losing the parallel work of those that compute.
- Sessions that depend on the times of the clicks, not on when they are tracked.
- A Redis that hangs costs a fraction of a second now and then, not the statistics.

**Non-Goals:**
- Starting Click Tracker without Redis. It still stops with an error then, which shows a wrong address or certificate at once. So a tracker that restarts during a Redis outage waits for it, and clicks wait in the stream.
- Filling in missing sessions after an outage.

## Decisions

**Every module takes a batch.** The reader delivers batches, publishing confirms them, and positions are saved per batch. Only the modules in between took single clicks.

```rust
trait TrackingModule {
    /// An error means that the whole batch must be repeated, because something
    /// outside the clicks is unavailable.
    async fn execute(&self, clicks: &mut Vec<TrackingPipeContext>) -> Result<()>;
}
```

Session and Aggregate implement it. Location, UserAgent and Message, which only compute, have a simpler one without an error (below). A click that can't be enriched goes on without that information. So an error has one meaning, and `Tracker` no longer checks whether the failed module is called `aggregate`.

**Only causes outside the clicks repeat a batch:** the stream doesn't take them, or the lease is lost. Those end, and giving up would lose clicks that wait safely in the stream. A click that fails by itself fails every time, so:

- **Modules that compute have no error to return.** Their trait is `fn enrich(&self, clicks: &mut [TrackingPipeContext])`.
- **A crash (panic) in one is caught** in the worker. The module then goes through the same part again, click by click, and leaves out the one that crashes: what the module may have half filled in is cleared, and the click goes on. The other modules still run for it. The slow way is used only for a part that crashed.
- **Aggregate skips a click without a message,** because Message crashed on it, as it does with one that is too large.
- **The panic's own message isn't logged,** only its place in the code: it may quote the browser text.
- **The log has the click's ID and the module,** not the address or the browser text, which are personal data.
- **Counted** in `tracker_module_errors_total{module}` and, for skipped clicks, `tracker_clicks_total{outcome="skipped"}`.

A crash that ends the whole process can't be caught, such as running out of memory or stack. It would still repeat. The restarts and the reader's lag show it.

*Alternative:* skipping a batch after a number of tries ends every loop, but an outage of a few minutes would then throw away up to 1,000 good clicks at a time.

**The tracker decides how much of a batch a module gets.** Location, UserAgent and Message only compute. If they got the whole batch, they would run on one core. Session and Aggregate wait for the network once per batch.

```
batch of up to 1,000 clicks
  Session                          whole batch: one request to Redis
  Location → UserAgent → Message   split evenly, one part per worker
  Aggregate                        whole batch: queue all, wait for the confirmation
```

They run one after the other on the same part, so a batch is split and joined only once, and keeps its order. Clicks no longer need to be split by visitor, so a very busy visitor doesn't hold up one worker. `InParts` does this. It is itself a module that gets the whole batch, so `Tracker` only goes through a list.

Session comes first because it needs only link, address and time, which come from the stream. It takes those of the clicks that have both, and calls `SessionDetector::detect(&[Visit]) -> Vec<Option<Session>>` once.

`Aggregate` also waits for the confirmation now, which `Tracker` did. Writing the messages was part of it at first, but took 2.5 of the 16 ms of a batch on one core. So it became the module Message, the last one in the workers.

`Init` is removed: it only wrote a log line for debug links.

*Alternatives:* moving only the session out of the modules is a smaller change, but leaves one step that works differently from all others. Separate services per module, with streams between them, would add delay, storage and more places where clicks can be repeated, and one tracker is far from its limit.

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

**The number of workers** (`pipeline.parallelism`) was chosen for waiting. Now they only compute, so the default is the number of processors. More or fewer made no difference.

## Results

Measured on 2026-12-29 with 500,000 clicks per run, old and new in turn, on the same computer as above:

| | Clicks per second | Processor time per click |
|---|---|---|
| 4 cores, before | 56,000 to 58,000 | 26 µs |
| 4 cores, after | 59,000 to 66,000 | 11 µs |
| 20 cores, before | 52,000 | 47 µs |
| 20 cores, after | 60,000 to 61,000 | 12 µs |

- Redis silent for a minute at 2,000 clicks per second: all 189,984 clicks stored, lag at most 0.8 seconds, sessions back after 5.4 seconds, and 4.2 seconds after Redis was replaced.
- 100,000 clicks spread over more than three hours, with the tracker killed twice while catching up: 60,000 sessions, as expected.

## Risks / Trade-offs

- [A repeated batch in which one visitor starts two sessions loses the first of them, because Redis only knows the latest] → Needs a crash and a batch with clicks of the same visitor more than 30 minutes apart, so a backlog with few visitors. Accepted.

- [A batch repeats for as long as the stream is unavailable, which looks like a loop] → That is intended. The alert on the reader's lag, a task of `replicated-click-stream`, makes it visible.
- [Catching a crash hides a bug] → It is logged as an error and counted.
- [Half a second is too short after a hiccup] → The batch is recorded without sessions and counted. An alert on `unavailable` belongs to the deployment.
- [A request that timed out was applied after all] → First clicks in it have no session, although Redis has counted one. Same loss as an outage, and counted.
- [Redis needs up to twice the memory] → `hetzner-cluster` has to plan for it. When full, Redis on AWS drops the least recently used sessions; those visitors count as new.
- [A visitor who is active during the deploy starts one more session, because of the new key] → Accepted.

## Migration Plan

Deploy Click Tracker as usual. To go back, deploy the previous version: it uses the old keys, so active visitors start one more session.
