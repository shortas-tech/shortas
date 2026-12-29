# Proposal

## Why

Click Tracker asks Redis for the visitor's session once per click, and each of its 64 workers sends its clicks one after another.

- **A Redis that hangs stops the statistics.** Every click then waits 5 seconds. Measured: from about 53,000 clicks per second down to about 12. The clicks are recorded without a session, so Sessions silently drops to zero.
- **Catching up counts too few sessions.** The 30 minutes are measured from when Redis handles a click, not from when the visitor clicked. After a pause, clicks that were hours apart are handled within seconds and become one session.
- **Clicks tracked again after a crash lose their session.** The first click of a session was already counted in Redis, so its repetition looks like a second one.
- **One bad click can stop everything.** If a click crashes a module, its batch is read and crashes again, forever. No such click is known, but browser detection works on text that visitors send.

Speed is a smaller reason: with Redis on the same computer, leaving out the session (and the place, which also needs the address) gains only about 25%. It matters more when Redis is on another server, because a batch waits for dozens of answers in turn.

## What Changes

- Every module of Click Tracker works on a batch of clicks instead of a single one, like the reader before it and Click Aggregator after it.
- The sessions of a whole batch are found with one request to Redis, in the order of the stream, by a module like the others.
- The 30 minutes are measured between the times of the clicks, however late they are tracked.
- A first click that is tracked again is again the first click of its session.
- Redis gets half a second per batch. After repeated failures Click Tracker stops asking for a few seconds at a time. Clicks are then recorded without a session, and a metric counts them.
- A click that crashes a module is recorded without the place or browser. Only an unavailable stream or a lost lease repeats a batch.
- Redis stores a session as a short text instead of JSON, under a new key. Old keys are ignored and expire within 30 minutes.

## Capabilities

### New Capabilities

- `click-sessions`: when a click starts a session, and what happens while the session store is unavailable.

### Modified Capabilities

- `click-recording`: new requirement that one click never holds up the others.

`click-analytics-views` keeps its definition and label of Sessions. The stored figures now match it after a pause too.

## Impact

- **`redirect/click-tracker`**: the module interface, all modules and `tracker.rs`; `core/session.rs`, `adapters/redis/session_detector.rs`, metrics and benches.
- **Redis**: up to about twice the memory, because sessions are kept for an hour instead of 30 minutes.
- **Click Router**: unchanged. It handles one request at a time, because a visitor waits for each.
- **ClickHouse and Click Aggregator**: unchanged. `session_first`, `session_clicks` and `is_unique` keep their meaning.
- **Docs**: metrics in `architecture.md`, Redis in `aws-runbook.md`.

Not included: keeping sessions in Click Tracker's memory or in ClickHouse, recognising visitors by anything but link and address, and several trackers reading one stream.
