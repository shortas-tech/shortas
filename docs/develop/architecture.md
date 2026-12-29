# Architecture

Shortas has two halves, which share little while they run:

- The **click path** answers short links as fast as possible and records each click.
- The **management path** is what people use through the dashboard: creating links, adding domains, reading statistics.

[![Shortas at a glance: the click path from Click Router over two event streams to ClickHouse, and the management path from the dashboard to the databases both use](../images/overview.svg)](../images/overview.svg)

The backend is written in Rust with Salvo and Tokio, the web apps in React and TypeScript. For the networks and services on AWS, see the [AWS diagram](../operate/deployment.md#aws).

## Click path

[![The journey of a click, from the short link through the event streams and ClickHouse to the dashboard's charts](../images/click-journey.png)](../images/click-journey.png)

The picture has an [interactive version](click-journey.html), which highlights how clicks are written and read, and shows which table feeds each chart. GitHub shows only its source, so open `docs/develop/click-journey.html` from your checkout in a browser.

**Click Router** is the public entry. For each request it

1. finds the link by domain and path, in a memory cache or else in MongoDB
2. chooses the destination by the link's conditions: country, language, device, browser, operating system, date or a random share of the visitors
3. answers with a redirect or a QR code. For a link that is paused, blocked or missing it shows a page from `pages`, a small nginx service.
4. puts the click on the event stream `hit-stream-main`

**Click Tracker** adds the visitor's country and city ([OpenGeoIP](https://github.com/opengeoip/databases)), the device and browser, and the session. It writes the result to `click-aggs-main`. Each step takes a batch of up to 1,000 clicks: Redis is asked once per batch, and what only needs computing is split among the processors.

A **session** is one visitor's clicks on a link, each within 30 minutes of the one before. A visitor is an IP address. Redis remembers each for an hour, and the times of the clicks decide, not when they are tracked. So catching up gives the same sessions, unless tracking was stopped for more than 30 minutes. While Redis is unavailable, clicks are stored without a session and never get one.

**Click Aggregator** stores the clicks in ClickHouse, one insert per batch.

**Conversion Attributor** does the same for conversions, which Click Router receives and puts on `conversion-stream-main`. It connects each one to its click by reading the clicks in ClickHouse, and keeps trying when a conversion arrives before its click. It is a process of its own, so that neither it nor Click Aggregator stops the other.

When a link changes, Click Router API announces it through RabbitMQ, and every Click Router drops its cached copy.

### No click is lost

- **A redirect never waits for the stream.** Click Router keeps up to 100,000 clicks in memory while the stream is unavailable. Only when that is full does it drop clicks, and counts them.
- **A position is saved only after the work is done.** Click Tracker, Click Aggregator and Conversion Attributor read through the shared crate `shortas-stream`. It commits a batch once it is published or stored, and repeats what failed. Records that can't be read are counted and skipped.
- **One click never holds up the others.** One that crashes a step of Click Tracker is stored without what that step adds, and counted.
- **A deploy loses and repeats nothing.** On SIGTERM a reader finishes its batch first. A crash can store one batch twice, because ClickHouse adds clicks up as they are inserted.
- **A late click counts for the time it happened,** not the time it was stored.
- **A process exits when one of its tasks stops,** and is started again.

`event_stream.provider` chooses the stream: `nats` locally and on Hetzner with one server, `kinesis` on AWS and `fluvio` on Hetzner with four servers. NATS will replace Fluvio there too, which keeps each click on one server only, once it has passed [its trial](../../trials/nats/README.md). On NATS and Kinesis:

- One instance of a reader reads the whole stream, and others wait. It holds a lease, in NATS or DynamoDB, next to its position. When it stops, the next one takes over at once; when it crashes, after about 30 seconds. A reader that lost its lease can't save a position.
- Clicks of one visitor on one link stay in order, except those that were sent again.
- A record without a confirmation is sent again, so a click can be stored twice when its confirmation was lost.

On NATS, the services create the streams and the bucket for positions if they are missing. `event_stream.nats` has the servers, the copies of each record (three in production) and the limits: a full stream deletes its oldest records, read or not. When NATS loses a server, it confirms nothing for up to 9 seconds, and Click Router holds up to 100,000 clicks meanwhile.

### Metrics of the click path

| Service | Local port | Look at |
|---|---|---|
| Click Router | 9092 | `clicks_dropped_total`; except on Fluvio also `clicks_publish_retries_total` and `conversions_publish_retries_total` |
| Click Tracker | 9093, inside Docker only | `tracker_clicks_total` by `outcome`, `tracker_publish_retries_total`, `tracker_module_errors_total`, `tracker_sessions_total` by `outcome`, `tracker_session_store_paused` |
| Click Aggregator | 9090 | `aggregator_clicks_processed_total`, `aggregator_insert_retries_total` |
| Conversion Attributor | 9095 | `conversion_records_total`, `conversion_events_waiting` |

The three readers also have these, with the prefix `tracker`, `aggregator` or `conversion`:

| Metric | Meaning |
|---|---|
| `<prefix>_stream_active` | 1 while this instance reads the stream |
| `<prefix>_stream_lag_seconds` | except on Fluvio: age of the oldest record that isn't handled yet |
| `<prefix>_stream_deleted_total` | NATS only: records the stream deleted before they were read, which are lost |
| `<prefix>_stream_errors_total` | reads that failed and were started again |
| `<prefix>_stream_skipped_total` | records the stream skipped, which were read again |
| `<prefix>_unreadable_total` | records that couldn't be read |

## Management path

**The Management API** is the only backend the dashboard, the admin panel and AI assistants talk to. It keeps users, workspaces, domains, plans and people's view of their links in PostgreSQL, and searches links in Elasticsearch. It writes links through **Click Router API**, and reads statistics through **Click Aggregator API**. It is the only place where plan limits and permissions are checked.

People sign in with Keycloak, or with Cognito on AWS. The Management API checks their OIDC tokens.

**Changes that must reach another system go through an outbox.** The Management API writes them to PostgreSQL in the same transaction as the change itself. A background task then updates the search index, registers links and domains for checks, and publishes notifications, and tries again if that fails. If several copies of the API run, [one of them does this](../../api/README.md#several-copies).

Click Router API, Click Aggregator API and the APIs of the verifiers don't ask who is calling. They must never be reachable from the internet.

## Background workers

| Worker | What it does |
|---|---|
| Route Verifier | Checks every destination of a link with Google Safe Browsing and blocks the link if one is unsafe. While the threat lists aren't ready, it checks nothing. |
| Route Icon Worker | Stores the icons of destinations, which the dashboard shows. Several copies share one queue, and one of them works at a time. Up to 100,000 link changes wait while none runs. |
| Domain Verifier | Checks the DNS records of custom domains |
| Cert Bot | Gets and renews certificates for verified domains |
| Notification Worker | Delivers notifications in the dashboard and by email |
| Billing Sync | Compares subscriptions with Polar once a day, in case a message about a payment was missed |

### Several copies

Services that only answer requests keep nothing that another copy needs, so any number can run. Where copies work in the background, they share the work:

| Service | How |
|---|---|
| Management API | One copy processes the outbox, the one that holds a lock in PostgreSQL |
| Domain Verifier, Route Verifier | A copy takes a due check by moving the next one 10 minutes ahead. If it dies, the check is due again after that. |
| Route Icon Worker | One queue, and one copy works at a time, so that the changes of a link stay in order |
| Notification Worker | One queue, and each message goes to one copy |

Click Tracker, Click Aggregator, Conversion Attributor and Cert Bot [must run only once](../operate/deployment.md).

### Messages

Click Router API keeps changes in memory while RabbitMQ is away, and announces them once it is back. Click Router and Click Tracker clear their caches whenever they reconnect, because they may have missed changes. The verifiers start no checks while RabbitMQ is away. A check whose result couldn't be published is made again.

The workers report results through RabbitMQ:

| Exchange | From | To |
|---|---|---|
| `domain.state.changed` | Domain Verifier | Management API, Cert Bot |
| `certificate.state.changed` | Cert Bot | Management API |
| `route.status.changed` | Route Verifier | Management API |
| `notifications` | Management API | Notification Worker |
| `cache.invalidation.routes` | Click Router API | Click Router, Route Icon Worker |
| `cache.invalidation.user_settings` | Click Router API | Click Router, Click Tracker |
| `cache.invalidation.conversions` | Click Router API | Click Router |
| `cache.invalidation.certificates` | Click Router API | Click Router |

## Custom domains and certificates

[![From a custom domain to a certificate: Domain Verifier checks DNS, Cert Bot gets a certificate from Let's Encrypt, and Click Router serves it](../images/custom-domain.svg)](../images/custom-domain.svg)

### Verification

A domain needs a TXT record at `_shortas-domain-challenge.<domain>` with its own value, and must lead to an address of Shortas. The dashboard recommends a CNAME to the target name (`APP__DNS__TARGET_NAME`), so the address can change without customers; an A record works too. The check looks only at the addresses the domain resolves to. Domain Verifier checks this again regularly and publishes every result.

The Management API computes the TXT value when the domain is added: `shortas-verify=` and 32 hex characters of HMAC-SHA256 over `<domain>:<owner's email>`, with `domain_verifier.txt_secret` as the key. So a domain that is removed and added again, or a new installation with the same secret, needs no new DNS record. The email isn't stored.

Shared domains, which people without a domain of their own can use, are listed in the Management API's setting `shared_domains.names`. They need no TXT record.

### Certificates

Cert Bot orders a certificate from Let's Encrypt when a domain is verified, and again 30 days before it expires. It publishes the result to `certificate.state.changed`: issued, with the expiry time, or failed. After each check that finds a domain verified it repeats what the domain has, so a lost message is made up for within 30 minutes. The Management API stores the result with the domain and shows it to the owner without asking another service.

Click Router handles TLS itself, also on AWS, where the load balancer in front passes connections through. It picks the certificate by the requested name and keeps it in memory. For a name without one, it uses the files in `tls.fallback_cert_path` and `tls.fallback_key_path`, or a certificate it creates at startup, which browsers reject. With `tls.sni_enabled = false` it always does that.

A load balancer that passes connections through may hide who opened them. The one on AWS keeps the visitor's address. For others, such as Hetzner's, Click Router reads it from a PROXY protocol header at the start of the connection, on both ports. That is off unless `network.proxy_protocol` is set, and only addresses in `network.trusted_proxies` are believed. Those must then always send the header, and `click_router_proxy_headers_total` counts by result how that goes.

## Notifications

The Management API publishes an event when somebody is invited to a workspace or accepts an invitation. Notification Worker turns it into a message in the dashboard, an email, or both. How it retries is in [its README](../../workers/notification-worker/README.md), and how to change the texts in [Contributing](contributing.md#notification-templates).

## Data

| Store | On AWS | Holds |
|---|---|---|
| MongoDB | DynamoDB | Links as Click Router needs them, certificates, settings of users, conversion settings, state of the verifiers and of Cert Bot |
| PostgreSQL | Aurora PostgreSQL | Users, workspaces, domains, links as people see them, plans, notifications, audit log |
| ClickHouse | ClickHouse on EC2 | Clicks, conversions and statistics |
| Elasticsearch | OpenSearch | Search index of links |
| Redis | ElastiCache | Sessions of visitors |
| Object storage | S3 | Icons and QR code logos, notification templates, old clicks of ClickHouse |
| NATS, or Fluvio on Hetzner with four servers | Kinesis | Streams of clicks and conversions |
| RabbitMQ | Amazon MQ | Announcements between services, notifications |

## Logs and metrics

Locally and on Hetzner, the services of the click path and most workers send warnings and errors to Loki, and Prometheus collects the metrics above. Grafana shows both: see [monitoring](../../redirect/monitoring/README.md). On AWS, everything is in CloudWatch: see the [runbook](../operate/aws-runbook.md).
