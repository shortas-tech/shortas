# Proposal

## Why

Several services can't run as more than one copy, or be stopped, without side effects. Hetzner is to be the first production environment (`hetzner-cluster`), where copies are added, removed and moved between servers all the time. No platform fixes these problems from the outside.

## What Changes

- **Clean shutdown.** Click Router, the Management API and the internal APIs handle SIGTERM: they stop taking new connections, finish open requests, and stop within a time limit. Click Router also publishes the clicks it still holds. Today these services don't handle SIGTERM, so they are killed.
- **Readiness.** Each of these services reports when it should no longer get traffic, separately from whether it is alive.
- **One copy per outbox message.** The Management API claims a message before working on it. Today two copies can read the same pending message, so a notification or email may go out twice. A message whose copy crashed is taken up again; today some message types stay in `Processing`.
- **Visitor addresses behind a TCP load balancer.** Click Router accepts the PROXY protocol, on both its HTTP and HTTPS ports, only when configured and only from trusted proxies. Hetzner's load balancer otherwise hides the visitor, so every click would get the load balancer's address and a wrong country.
- **Shared work for Route Icon Worker.** Its copies share one durable queue. Today each copy handles every event, and events that arrive while none runs are lost.
- **Verifiers.** Two copies of Domain Verifier or Route Verifier must not check the same item at the same time.

Not included: several copies of Cert Bot or of a stream reader reading side by side, and the event stream itself (`replicated-click-stream`).

## Capabilities

### New Capabilities

- `service-replicas`: how services behave when copies are added, removed or stopped: shutdown, readiness, and sharing background work.

### Modified Capabilities

- `client-address`: a trusted proxy may also forward the address with the PROXY protocol, not only with a header.

## Impact

- **`redirect/click-router`**: servers for ports 4433 and 5800, shutdown, settings.
- **`redirect/click-router-api`, `redirect/click-aggregator-api`**: shutdown and readiness.
- **`api`**: outbox repository and processor, shutdown; probably a migration for the claim.
- **`workers`**: `route-icon-worker`, `domain-verifier`, `route-verifier`.
- **AWS** benefits from everything except the PROXY protocol, which stays off there.
