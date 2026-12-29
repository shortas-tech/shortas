# Tasks

## 1. Session store

- [ ] 1.1 Change `SessionDetector` to take a batch of visits and return a session or nothing for each
- [ ] 1.2 Write the script for a whole batch, with the text state, the window between click times and the 1 hour expiry. Test against Redis: every scenario of the first three requirements, order within a batch, and 1,000 clicks in one call
- [ ] 1.3 Add the limit of half a second, the break after 3 failures, and a new connection for each try after a break. Unit-test the break without Redis
- [ ] 1.4 Test against Redis that hangs, is restarted (and has forgotten the script), and disappears without closing the connection: sessions are back within 10 seconds

## 2. Click Tracker

- [ ] 2.1 Find the sessions in `Tracker::handle` before splitting the clicks. Remove the session module, and keep its log line for debug links
- [ ] 2.2 Split clicks evenly among workers. Remove the grouping by visitor and its tests
- [ ] 2.3 Add `tracker_sessions_total` and `tracker_session_store_paused`, which read 0 from the start
- [ ] 2.4 Test that a batch is published without sessions when the store fails, and that clicks without an address or link aren't counted as failures
- [ ] 2.5 Update the benches

## 3. Check with real services

- [ ] 3.1 Repeat the speed measurement of the design with 4 and 20 cores: not slower than before. Choose the default of `pipeline.parallelism` by it
- [ ] 3.2 Stop Redis from answering for a minute at 2,000 clicks per second: every click is stored and the lag stays below 5 seconds
- [ ] 3.3 Track a backlog with clicks hours apart, and kill the tracker while it catches up: ClickHouse has the expected number of sessions

## 4. Documentation

- [ ] 4.1 Architecture: how sessions are found, and the new metrics
- [ ] 4.2 AWS runbook: what a missing or full Redis does now, and which metric shows it
