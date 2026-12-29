# Tasks

Each group can be merged on its own. Group 1 comes first; the others depend only on it.

## 1. Stopping and readiness

- [x] 1.1 Add the stop signal helper and the `shutdown` settings to `shortas-common`, and use it in the three stream readers instead of their own code. Verify with tests for both signals, and that the readers' tests still pass.
- [x] 1.2 Use it in Click Router API, Click Aggregator API, Domain Verifier and Route Verifier, with `/public/ready`. Verify with a test per service, or one shared one, that a slow request is finished after SIGTERM, that readiness fails meanwhile, and that a request that never ends doesn't prevent the exit.
- [x] 1.3 Use it in the Management API, which waits for its background tasks. Make `/health/ready` a flag and move the report to `/health/dependencies`. Verify the same as 1.2, and that readiness stays 200 with search stopped while the report names search.
- [x] 1.4 Use it in Cert Bot, Notification Worker, Billing Sync and Route Icon Worker. Verify that each container exits by itself within 10 seconds of `docker stop`, with exit code 0, and that Notification Worker loses no event that way.
- [x] 1.5 Document the settings and addresses in `docs/operate/aws-settings.md` and `docs/develop/management-api.md`, and correct the sentence about `/health` in the AWS runbook. Verify that `.github/scripts/check-docs.py` passes and that every documented address answers in the local stack.

## 2. Click Router

- [x] 2.1 Serve port 5800 with `axum_server` and stop both ports gracefully, with `/ready` on the metrics port. Verify that the existing tests pass, and with a test that a request open on either port at SIGTERM is answered.
- [x] 2.2 Publish held clicks before the exit, for Kinesis and Fluvio. Verify with tests that a full queue is emptied, and that with an unavailable stream the exit is on time and logs the number lost. In the local stack, stop Click Router during 50,000 redirects and compare the clicks stored with the redirects answered.
- [x] 2.3 Measure requests per second over HTTP and HTTPS before and after 2.1. Verify that neither is more than 5% slower.

## 3. PROXY protocol

- [x] 3.1 Add the acceptor and the setting `network.proxy_protocol`, including the error for an empty list of trusted proxies. Verify with tests for versions 1 and 2, IPv4 and IPv6, a connection of the proxy's own, and a header that is missing, broken, too long, cut into single bytes, or never completed.
- [x] 3.2 Hand the address to the handlers for clicks and conversions, and count the results in a metric. Verify every scenario of the `client-address` spec on both ports, including `X-Forwarded-For` together with a PROXY header.
- [x] 3.3 Try it behind a real proxy that sends the header, such as HAProxy in Docker, in TCP mode for both ports. Verify that a click through it is stored with the client's address, and that turning the setting off on either side fails visibly.
- [x] 3.4 Document it in the Hetzner README and the architecture page, and correct the README's claim that clients connect to Click Router directly. Verify that `check-docs.py` passes.

## 4. Outbox

- [x] 4.1 Process messages only while holding the advisory lock, on a connection of its own with keepalive settings, and take up interrupted messages of every type when getting it. Verify against a real PostgreSQL that of two processors only one works, that 100 messages are each processed once, and that a stop hands over at once.
  - 2026-12-29: six tests in `outbox_worker.rs`, against PostgreSQL 15.
- [x] 4.2 Stop working when the lock's connection is lost. Verify by ending that connection in PostgreSQL that no further message is started, and that the other processor continues within a minute. Repeat it with the network cut instead, for example with `docker network disconnect`.
  - 2026-12-29: with `docker network disconnect` halfway through 100 invitations, the other copy took over after 31 to 33 seconds. The one cut off started no other message, also after its network was back.
- [x] 4.3 Run two copies of the Management API in the local stack, send 100 invitations, and kill the working copy halfway. Verify that all are delivered, and that at most the one being processed at the kill is delivered twice.
  - 2026-12-29: with two copies of the real API, and a PostgreSQL and RabbitMQ of their own instead of the local stack. All 100 were published to the exchange once each, in two rounds with a kill and four with the network cut. Notification Worker did not run, so no email was sent.
- [x] 4.4 Document the lock and the need for a direct connection in `api/README.md`. Verify that `check-docs.py` passes.

## 5. Route Icon Worker

- [x] 5.1 Read from the shared durable queue with a single active consumer, and confirm after handling. Verify against a real RabbitMQ that with two copies an event is handled once, that an event published while none runs is handled later, and that one interrupted by a kill is handled again.
  - 2026-12-29: also with two copies of the real worker, one of them ended with `kill -9` while it fetched an icon.
- [x] 5.2 Handle up to 8 links at once, in order per link. Verify with a test that a slow first change of a link doesn't overwrite a fast second one, and that other links don't wait for it.
- [x] 5.3 Check the queue's settings on RabbitMQ 3 and 4, also with quorum queues as the default type. Verify that the worker starts and reads on each, and that the queue stays within its limit.
  - 2026-12-29: all six queue tests pass on RabbitMQ 3.13 and 4.4, each with classic and quorum queues as the default. Click Router API now sends link events as persistent: in a classic queue, waiting events were lost when RabbitMQ restarted.

## 6. Verifiers

- [x] 6.1 Add taking a due item to Domain Verifier's stores, and use it. Verify against MongoDB and DynamoDB Local that of two simultaneous attempts one succeeds, that an item that isn't due can't be taken, and that it is due again after 10 minutes. Verify that a check asked for by the owner is still made at once.
  - 2026-12-29: also with two copies of the real service, MongoDB and RabbitMQ: 100 due domains, each checked and published once.
- [x] 6.2 The same for Route Verifier. Verify also that nothing is taken while Safe Browsing isn't ready, and that destinations changed during a check are checked at once.
  - 2026-12-29: the same with 100 links and a stand-in for Safe Browsing. Killed during a check, a link was due again after 10 minutes and checked by the next copy; the 10 minutes were skipped by changing the time in the database.

## 7. Everything together

- [x] 7.1 In the local stack with two copies of each service that may have them, restart the copies one after another while links are opened, created and changed. Verify that no request fails, apart from connections to a container that Docker has already removed, that all clicks are stored, and that no notification is sent twice.
  - 2026-12-29: in a separate setup made from the local stack's Compose files, with the published images, databases of its own and a load balancer that never retries. 36 restarts, during about 9,500 requests: none failed. All 8,216 clicks were stored, each of 100 invitations was sent by email once, and all 300 link changes reached Route Icon Worker once.
  - Two problems were found and fixed: `pages` stopped without telling the load balancer, and two copies of the Management API that started for the first time together both created the shared domain, so one stopped with an error.
  - A restart of RabbitMQ lost link changes: 70 of 303 events, and 9 openings afterwards led to the old destination. 7.3 fixes this.
- [x] 7.2 Update the statement on what must run only once in `docs/operate/deployment.md` and the architecture page. Verify that it matches the specs and that `openspec validate safe-service-scaling --strict` passes.
- [x] 7.3 Keep changes of links while RabbitMQ is away, and clear caches after reconnecting to it. Verify that after a restart of RabbitMQ no link leads to an old destination and no icon event is missing.
  - 2026-12-29: two copies of the real Click Router and Click Router API, with RabbitMQ stopped during 756 changes of 252 links. Without the fix, 323 icon events were lost and 50 of 504 openings led to an old destination; with it, none. The same after a hard kill, except that 6 of 260 links had the icon of an earlier destination, see the risks in the design. With only Click Router cut off, none of 40 openings was wrong.
- [x] 7.4 Count a check as done only once its result is published. Verify that after an outage of RabbitMQ during checks every result has arrived.
  - 2026-12-29: two copies of each real verifier, 400 domains and 400 links due, half of the links unsafe according to a stand-in for Safe Browsing, and RabbitMQ killed for about 4 seconds during the checks. Without the fix, 257 domain results and 50 link results arrived, and 175 of 200 unsafe links would have stayed open until the next check. With it, all 800 arrived, one of them twice.
