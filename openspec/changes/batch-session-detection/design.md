# Design

## Context

`Tracker::handle` splits each stream batch (up to 1,000 hits, 500 ms) round-robin across workers. Each worker runs `Init → Location → Session → UserAgent → Aggregate` for one hit at a time. `EnrichSessionModule` is the only step that does network I/O on every hit: one `EVALSHA` with a 5 s timeout against `sessions:{route}:{ip}`. That key holds a JSON string, and every call decodes it, increments it, re-encodes it, then runs `SET` and `EXPIRE`. The key's TTL (30 min) is the session window, so the window is measured in Redis processing time. A failed lookup is only logged, so the click is stored with `is_unique = false`.

`hit.route` and `hit.ip` come from the stream record, not from an earlier module. Sessions can therefore be resolved for a whole batch before any worker runs.

See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- One Redis round trip per batch for session detection.
- A session decision that depends on click times only, not on processing lag or on how hits are spread across workers.
- A Redis outage costs at most one short timeout per batch, then nothing, until Redis is back.

**Non-Goals:**
- Changing which hits take part in sessions. Today that is any hit with a route and an IP; that stays.
- Changing visitor identity (route + IP), the 30-minute window, or anything stored in ClickHouse.
- Any session cache in the tracker's own memory.

## Decisions

### 1. Resolve sessions in a batch pass in `Tracker::handle`, not in the per-hit module

`handle` parses the hits, collects `(route_id, ip, utc)` for those that have both route and IP, and calls a new `SessionDetector::detect_batch(&[SessionKey]) -> Result<Vec<Option<Session>>>` once. Each result goes into its hit's `TrackingPipeContext` before the hits are split across workers. `EnrichSessionModule` drops out of the per-hit module list, and the debug trace log it wrote moves into the batch pass.

The Redis adapter sends one `EVALSHA` per key in a single pipeline (`redis::pipe()`), in stream order. Redis runs a pipeline's commands in order, so two hits from the same visitor in one batch are applied in the order they arrived, whichever worker later handles them. That fixes the ordering race without changing how hits are assigned to workers.

*Alternatives:* pipelining inside each worker cuts round trips only by the number of workers and keeps the ordering race. Grouping hits by route+IP and sending them with MGET/MSET from Rust needs a read-modify-write across two round trips and loses atomicity when there is more than one tracker.

### 2. Hash state and a click-time gap check in one Lua script

The key becomes `sess:{route}:{ip}`, a hash with the fields `first`, `last` and `count`. The script receives the click time in milliseconds, the window, and the TTL:

```
if no key or click - last > window:   first = click, last = click, count = 1
else:                                  count += 1, last = max(last, click)
PEXPIRE key ttl
return {first, count}
```

The script returns a two-element array instead of JSON, so the Rust side parses no JSON. The new prefix means old JSON keys are never read; they expire within 30 minutes.

A click earlier than `last` (out of order, or replayed after a crash) increments the count and never opens a new session. A replayed first click therefore does not count as a second session, the same as today.

*Alternatives:* `HINCRBY` + `HSETNX` without Lua cannot reset a session on the gap check in one atomic step. Keeping the JSON value works, but leaves cjson on every hit for no benefit.

### 3. TTL is a retention bound, not the window

The window is checked against `last`, so the TTL only needs to outlive the longest processing lag the tracker should tolerate. The default is 2 hours, configurable as `redis.session_ttl_secs`. If the tracker falls further behind than that, a returning visitor's click starts a new session. That is the same error as today, only much rarer. Memory grows roughly 4× for idle keys, still a few hundred bytes each.

### 4. Fail fast: batch timeout and breaker

- One timeout for the whole pipeline, default 500 ms and configurable, replacing 5 s per hit.
- A breaker in the adapter: after 3 consecutive failed batches it is open for 30 s, and `detect_batch` returns `Ok` with every entry `None` without calling Redis. After 30 s it lets one batch through to probe.
- A click whose session is `None` is published as it is today (`session_clicks = 0`, `session_first` = epoch, `is_unique = false`). The batch is not failed, so the stream keeps moving.
- New metrics: `click_tracker_sessions_total{outcome="resolved|unresolved"}` and `click_tracker_session_breaker_open` (gauge). `MODULE_ERRORS{module="session"}` stops counting session failures because session detection is no longer a per-hit module.

*Alternative:* failing the batch so it gets retried would keep Sessions exact, but it stalls all click recording behind Redis. With throughput as the goal, losing Sessions during an outage, and counting the loss, is the better trade.

## Risks / Trade-offs

- [A 1,000-key pipeline is one large request; one slow Redis call delays the whole batch] → It is bounded by the batch timeout. The per-key script is O(1), so a 1,000-key pipeline is well under the time 1,000 sequential calls take now.
- [During the deploy, old and new trackers use different key prefixes, so a visitor active across the switch gets one extra session] → It lasts at most one window and only affects visitors active during the deploy. Accepted.
- [Sessions undercount while the breaker is open] → The `unresolved` metric shows exactly how many clicks are affected. Alert on it.
- [More than one tracker instance] → Unchanged: the Lua script stays atomic per key, and order holds within one instance's batch, which is the only order the stream guarantees.

## Migration Plan

Deploy the tracker as normal. No Redis or ClickHouse migration is needed. To roll back, redeploy the previous tracker: it reads the old prefix, which is either empty or expired by then, so returning visitors get at most one extra session.

## Open Questions

- The default values for the batch timeout, the breaker threshold, and the TTL can be tuned from production metrics after rollout without changing the approach.
