# Design

## Context

See `proposal.md` for the reasons and `specs/` for the behaviour. What the code does today:

- Only Click Tracker, Click Aggregator and Conversion Attributor handle SIGTERM. The Management API, Notification Worker and Billing Sync handle only SIGINT; the others nothing. In a container the service is process 1, for which the kernel ignores an unhandled SIGTERM, so it runs on until it is killed.
- The outbox processor reads pending messages, then marks each as `Processing` without checking whether another copy did. After a start it takes up only three of the message types again.
- `/health/ready` of the Management API fails when search or storage fails.
- Route Icon Worker reads from a temporary queue of its own and confirms an event before handling it.
- The verifiers read due items and set the next check only after the check.
- Click Router uses `axum_server` for HTTPS and `axum::serve` for HTTP. Handlers read the peer from `ConnectInfo`.

## Goals / Non-Goals

**Goals:**

- The same images work on Kubernetes, ECS and Docker Compose, with settings only for what differs.
- Prefer one active copy with a quick successor over sharing, where the work is small. It keeps the order, and this project uses the pattern already for the stream readers.

**Non-Goals:**

- More throughput for the outbox.
- Exactly-once processing. A crash can always repeat the change that was being worked on.

## Decisions

### 1. One helper for stopping

`shortas-common` gets a small module that turns SIGTERM and SIGINT into a cancellation token. Every service uses it, and the three readers replace their own copies of that code.

For services that answer requests:

```
 SIGTERM
   |-- readiness fails
   |-- keep accepting            shutdown.accept_seconds    default 0
   |-- stop accepting, finish    shutdown.request_seconds   default 5
   |-- finish background work    shutdown.finish_seconds    default 4
   exit
```

`pages` is nginx, which would stop at once. A small script starts it, and does the first two steps with the same setting.

A worker without requests has the last two limits together. The stream readers keep their own limit of 8 seconds.

The defaults add up to less than the 10 seconds after which Docker kills a container. Kubernetes and ECS allow 30, so `hetzner-cluster` sets `accept_seconds` to what its load balancers need. On AWS it stays 0, because ECS takes a task out of the load balancer before it stops it.

- **A `preStop` sleep in Kubernetes** instead of `accept_seconds`: would work there, but readiness would not change, and other platforms would need their own trick.

### 2. Readiness is a separate address

| Service | Alive | Ready |
|---|---|---|
| Click Router | `/health` on the metrics port | `/ready` on the metrics port |
| Click Router API, Click Aggregator API, both verifiers | `/public/health` | `/public/ready` |
| Management API | `/health/live` | `/health/ready` |
| `pages` | none | `/health` |

Readiness is a flag in the process and asks nobody else. If it asked the database, an outage there would remove all copies at once, and visitors would get the load balancer's error instead of an answer of ours. The Management API's present report of its dependencies moves to `/health/dependencies`, where it also covers the database, which it always called fine, and Click Router API, which it checked but left out. No Terraform, Compose file or script uses `/health/ready` today, so nothing has to change with it. The AWS runbook says that `/health` names what can't be reached, which it doesn't, and is corrected.

### 3. Publishing held clicks

The clicks wait in memory, in a queue inside each stream's producer. Click Router's `HitRegistrar` gets a method that waits until nothing is waiting or being sent, and gives up at the time limit with the number left. It is called after the last request is finished.

Both providers count the records that are queued or being sent. Fluvio's client also keeps records in batches of its own, so for Fluvio the clicks sent in the last 10 seconds are remembered with their confirmation, and the end flushes the batches and waits for those. `replicated-click-stream` later replaces the Fluvio part.

### 4. A PostgreSQL advisory lock for the outbox

The processor takes a session-level advisory lock on a connection of its own. The copy that holds it processes messages; the others try again every few seconds.

- **When the holder stops,** it finishes its message and releases the lock.
- **When it crashes,** PostgreSQL releases the lock with the connection. If the server vanishes without closing it, keepalive settings on that connection make PostgreSQL notice within a minute.
- **When it is cut off,** it notices, because it marks every message as `Processing` on the lock's own connection. That can't succeed once the lock is lost, not even late, when the network returns. The message being worked on at that moment can be repeated by the successor.
- **On taking the lock,** all messages in `Processing` go back to `Pending`, of every type: nobody else can be working on them.

Alternatives:

- **Claiming rows with `FOR UPDATE SKIP LOCKED`:** all copies would work, but two messages about one link could be processed at the same time and in the wrong order, for example indexing it while its removal is processed. It also needs expiry times and a migration.
- **A lease in a table:** the same effect as the lock with more code.

Expiring invitations and cleaning up old messages run in the same loop, so they are done by one copy as well. Sending conversion coverage may keep running in every copy: it sends the present state, and finishing an activation checks its status in the same statement.

### 5. PROXY protocol

An acceptor in front of the TLS acceptor reads the header, for both ports. The HTTP port moves from `axum::serve` to `axum_server`, which has the same acceptors and a graceful stop.

- **Settings:** `network.proxy_protocol`, off by default. It uses the existing `network.trusted_proxies`.
- **Reading:** exactly the bytes of the header, never more, because the TLS handshake follows. Length is limited, and the time counts towards the handshake limit.
- **Parsing:** with the `ppp` crate, which is widely used and handles both versions. If it can't be used without reading past the header, a small parser of our own replaces it.
- **Passing on:** the acceptor puts the address into the request's extensions. A layer of the router then replaces `ConnectInfo` with it, so handlers and the rules for `X-Forwarded-For` stay as they are. The acceptor can't set `ConnectInfo` itself, because the server sets it afterwards.
- **Others:** a connection from an address that isn't trusted is served as usual, with its own address. A header it sends is not HTTP or TLS, and fails as such.
- **Metric:** `click_router_proxy_headers_total` by result. A connection closed before its header is complete has a result of its own, because health checks that only connect do that all the time.

The metrics port never expects a header.

### 6. One active reader for icons

Route Icon Worker declares a durable queue with a fixed name, bound to the same exchange, with RabbitMQ's *single active consumer*. RabbitMQ gives events to one copy and moves to the next when it disappears.

The active copy handles up to 8 links at once. An event waits while an earlier one of the same link is being handled, so the changes of one link stay in order and other links don't wait for a slow site. An event is confirmed after it was handled, successfully or not: a site without an icon isn't tried again, as today.

The queue is limited to 100,000 events and drops the oldest beyond that, so a worker that is off for long can't fill the broker.

- **Spreading links over 8 fixed lanes by ID:** as simple, but links that share a lane with a slow site would wait for it.
- **Letting all copies read the queue:** more throughput, but a slow fetch in one copy could overwrite the newer icon stored by another.

### 7. Verifiers move the next check first

Before checking an item, a verifier sets its next check to 10 minutes from now, on condition that it is still due. If the condition fails, another copy has it, and the item is skipped. After the check, the next one is set as today. If the copy dies, the item is due again after 10 minutes. A result counts only if the item's next check is still the one set when it was taken. Otherwise it was changed or checked meanwhile, for example because its owner asked, and an older result must not replace the newer one. The item stays taken until RabbitMQ has confirmed the result, because the Management API only blocks a link or accepts a domain once it receives it. If RabbitMQ is known to be away, nothing is taken; if publishing fails, the item is due again at once.

This needs no new field, and both stores support it: a filtered update in MongoDB, a conditional one in DynamoDB. Route Verifier asks Safe Browsing whether it is ready before it takes anything, as today. A link whose destinations change during a check becomes due at once, as today. Items are taken one at a time, not as a batch, so the 10 minutes only have to cover one check.

## Risks / Trade-offs

- [Changes that wait for RabbitMQ are kept in memory, so stopping Click Router API during an outage loses them] → It logs how many. Redirects are still right, because Click Router clears its caches when it reconnects; only icons can be missing or outdated.
- [A link changed several times during an outage through different copies of Click Router API may end up with the icon of an earlier destination, because each copy announces its own changes] → Accepted: only the icon in the dashboard is affected, until the next change. An outbox in the links' database would avoid it.
- [After an outage, all copies of Click Router start with empty caches and ask the database for every link again] → Each link is read once per copy, as after a release.
- [Two versions run side by side during the first release with this change: the old one doesn't know the lock or the claims] → A message or check may be repeated once. There are no customers yet.
- [A connection pooler would break the advisory lock] → Noted in the settings. A second copy would show it at once: the test with two copies runs against the real setup in `hetzner-cluster`.
- [A failed readiness flag hides a broken dependency from the load balancer] → That is the intention. Alerts watch the dependencies instead.
- [An existing queue can't be declared again with other properties] → The name is new. Changing its properties later needs another new name.
- [A connection still in its TLS handshake is closed when Click Router stops accepting] → `accept_seconds` gives load balancers time to send new connections elsewhere first.
- [Long requests are cut at the time limit] → Redirects and API calls are short. Streams to AI assistants over `/mcp` are cut, and clients connect again.
- [PROXY protocol on at the load balancer but off in the service, or the reverse, breaks all short links] → Both are set in one place in `hetzner-cluster`, and its tests cover it.

## Migration Plan

No data changes. Services can be released in any order. The temporary queues of the old Route Icon Worker disappear with it. To go back, release the previous version and delete the new icon queue, which would otherwise fill up to its limit.
