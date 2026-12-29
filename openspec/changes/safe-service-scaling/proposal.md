# Proposal

## Why

Several services can't run as more than one copy, or be stopped, without side effects. Hetzner is to be the first production environment (`hetzner-cluster`), where copies are added, removed and moved between servers all the time. No platform fixes these problems from the outside.

## What Changes

- **Clean shutdown.** Every service with an API, and the background workers, handle SIGTERM: they stop taking new work, finish what is open, and stop within a time limit. Click Router also publishes the clicks it still holds. Today only the three stream readers do; the others ignore the signal until they are killed.
- **Readiness.** Click Router and the services with an API report when they should no longer get traffic, separately from whether they are alive. The Management API's `/health/ready` no longer fails while search or storage is down, which would take every copy out of service at once. That report moves to `/health/dependencies`.
- **One copy works on the outbox.** Only one copy of the Management API processes outbox messages at a time, and another takes over when it stops. Today two copies can read the same pending message, so a notification or email may go out twice. Messages interrupted by a crash are taken up again; today some types stay in `Processing` forever.
- **Visitor addresses behind a TCP load balancer.** Click Router accepts the PROXY protocol, on both its HTTP and HTTPS ports, only when configured and only from trusted proxies. Hetzner's load balancer otherwise hides the visitor, so every click would get the load balancer's address and a wrong country.
- **No icon event lost or handled twice.** Route Icon Worker's copies share one durable queue, read by one copy at a time, which works on several links at once. Today each copy handles every event, and events that arrive while none runs, or that a stopping copy still holds, are lost.
- **Verifiers claim what they check.** Two copies of Domain Verifier or Route Verifier no longer check the same item at the same time.

Not included: several copies of Cert Bot or of a stream reader, a certificate order interrupted by a stop, and the event stream itself (`replicated-click-stream`).

## Capabilities

### New Capabilities

- `service-replicas`: how services behave when copies are added, removed or stopped: shutdown, readiness, and sharing background work.

### Modified Capabilities

- `client-address`: a trusted proxy may also forward the address with the PROXY protocol, not only with a header.

## Impact

- **`redirect/shortas-common`**: shared handling of the stop signal.
- **`redirect/click-router`**: servers for ports 4433 and 5800, shutdown, settings.
- **`redirect/shortas-stream`**: waiting until queued records are published.
- **`redirect/click-router-api`, `redirect/click-aggregator-api`**: shutdown and readiness.
- **`api`**: outbox processor, health endpoints, shutdown. No database migration.
- **`workers`**: all of them for the stop signal; the queue of `route-icon-worker`, and the stores of both verifiers.
- **PostgreSQL**: the Management API needs one more connection per copy, made directly and not through a pooler that shares connections between transactions.
- **AWS** benefits from everything except the PROXY protocol, which stays off there. Its health checks keep their addresses.
