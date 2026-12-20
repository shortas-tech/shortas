# Proposal

## Why

The click tracker detects sessions with one Redis call per hit, and each worker sends its hits one after another. A batch of 1,000 hits costs hundreds of sequential round trips, which makes Redis latency the tracker's main cost. If Redis slows down or goes away, every hit waits up to 5 seconds, which stalls the stream for minutes while Sessions silently drops to zero. The session window is also measured when Redis processes the hit, not when the click happened. As a result, catching up on a backlog merges clicks that were hours apart into one session.

## What Changes

- Sessions for a whole batch are resolved together in one pipelined Redis request, sent in stream order, instead of one request per hit inside each worker.
- The 30-minute window is measured between click times. A click more than 30 minutes after the visitor's previous click on the route starts a new session, however fast the tracker processes it.
- Session state is stored as a Redis hash updated by one Lua call (first, last, count, expiry) instead of JSON decoded and re-encoded on every hit. Old JSON keys are ignored and expire within 30 minutes.
- Session detection fails fast: a short timeout per batch, and a breaker that stops calling Redis for a while after repeated failures. A click whose session could not be resolved is recorded without a session flag and counted in a metric, and the batch is not delayed.

## Capabilities

### New Capabilities
- `click-sessions`: how the tracker decides whether a click starts a session (visitor key, 30-minute window on click time, order within a batch), how fast that decision must be, and what happens when the session store is unavailable.

### Modified Capabilities
- None. `click-analytics-views` keeps its definition and label for Sessions; this change makes the stored flag match that definition during backlogs.

## Impact

- `redirect/click-tracker`: `core/session.rs` (batch trait), `adapters/redis/session_detector.rs` (Lua script, pipelining, timeout, breaker), `core/pipe/modules/clicks/session.rs`, `tracker.rs` (a batch-level session pass before the per-hit workers), `metrics`, `benches/full_pipeline.rs`.
- Redis: the key layout changes from a JSON string to a hash under a new key prefix. No migration is needed; old keys expire.
- ClickHouse schema and the aggregator: unchanged. `session_first`, `session_clicks` and `is_unique` keep their meaning.
- Out of scope: an in-process session cache, moving sessions to ClickHouse, and identifying visitors by anything other than route and IP.
