# Tasks

## 1. Session store

- [ ] 1.1 Change `SessionDetector` to take a batch of visits and return a session or nothing for each
- [ ] 1.2 Write the script for a whole batch, with the text state, the window between click times and the 1 hour expiry. Test against Redis: every scenario of the first three requirements, order within a batch, and 1,000 clicks in one call
- [ ] 1.3 Add the limit of half a second, the break after 3 failures, and a new connection for each try after a break. Unit-test the break without Redis
- [ ] 1.4 Test against Redis that hangs, is restarted (and has forgotten the script), and disappears without closing the connection: sessions are back within 10 seconds

## 2. Modules in batches

- [ ] 2.1 Change `TrackingModule` to take a batch, and Location and UserAgent with it. Remove `Init`
- [ ] 2.2 Let the pipeline say which modules get the whole batch and which get parts. Split evenly among workers, join in the same order, and remove the grouping by visitor
- [ ] 2.3 Let Aggregate queue the whole batch and wait for its confirmation. An error of any module repeats the batch, without looking at the module's name
- [ ] 2.4 Test that a batch keeps its order and loses no click for any size and number of workers, that an error leaves the batch uncommitted, and that clicks without an address, link, browser or known place are published
- [ ] 2.5 Update the benches

## 3. Sessions in the pipeline

- [ ] 3.1 Let the session module find the sessions of the whole batch, as the first module. Keep its log line for debug links
- [ ] 3.2 Add `tracker_sessions_total` and `tracker_session_store_paused`, which read 0 from the start
- [ ] 3.3 Test that a batch is published without sessions when the store fails, and that clicks without an address or link aren't counted as failures

## 4. Check with real services

- [ ] 4.1 Repeat the speed measurement of the design with 4 and 20 cores, in longer runs: not slower than before. Choose the default of `pipeline.parallelism` by it, and move building the clicks to the workers if Aggregate is the limit
- [ ] 4.2 Stop Redis from answering for a minute at 2,000 clicks per second: every click is stored and the lag stays below 5 seconds
- [ ] 4.3 Track a backlog with clicks hours apart, and kill the tracker while it catches up: ClickHouse has the expected number of sessions

## 5. Documentation

- [ ] 5.1 Architecture: how the tracker works through a batch, and the new metrics
- [ ] 5.2 AWS runbook: what a missing or full Redis does now, and which metric shows it
