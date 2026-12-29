# Design

## Context

Domain Verifier publishes the result of every DNS check to the fanout exchange `domain.state.changed`: every 30 minutes for a verified domain, every 5 for others. The Management API stores it, and Cert Bot orders a certificate if the domain is verified and has none that lasts another 30 days. To find that out, Cert Bot already reads the stored certificate from Click Router API at every such message.

Cert Bot knows how each order ends, but writes it only to its log and its own store. It publishes nothing. An order normally ends one or two minutes after the check.

## Goals / Non-Goals

**Goals:**
- What Cert Bot knows reaches the owner in the same way as the result of a DNS check does.
- A lost message corrects itself.

**Non-Goals:**
- Showing the reason why Let's Encrypt refused. It is in Cert Bot's log.
- Changing the admin panel, or the check for a certificate when a conversion is activated. Both still ask Click Router API.
- A history of certificates.

## Decisions

**Cert Bot publishes, the Management API stores.** This is how DNS results and link checks already work.
- *The Management API asks Click Router API when a user opens the page:* makes the page depend on another service, and "none yet" can't be told from "failed" without guessing by time.
- *Click Router API publishes when a certificate is stored:* it never learns of a failure.

**Two kinds of report, `issued` and `failed`; the state is worked out from them.** The message is `{ "domain_name", "result": "issued" | "failed", "expires_at" }`, with the time in milliseconds as in `domain.state.changed`, and only for `issued`. The API keeps two values per domain:

| Report | `certificate_expires_at` | `certificate_failed_at` |
|---|---|---|
| `issued` | set | cleared |
| `failed` | unchanged | set to now |

The state is then, in this order: a future expiry is `valid`, a past one `expired`, a failure `failed`, and nothing `issuing`.
- A failed renewal doesn't hide a certificate that still works, and an expired one needs no message.
- *A third report when an order starts:* a domain that can't get a certificate would switch between "No certificate" and "Issuing certificate" every 30 minutes.

**Domains are matched by name.** Cert Bot's orders have no domain ID, and a certificate belongs to a name. Names are unique in `route_domains`. A report for a name that doesn't exist is acknowledged and ignored.

**Cert Bot reports in two places.**
1. When an order ends: after the certificate is stored, and wherever `Certificate order failed` is logged.
2. When a domain is found verified and has a certificate, whether or not it is due for renewal. This repeats lost reports and fills in the domains that exist today.

A failure is repeated by itself, because the next check starts a new order.

**Publishing never holds up an order.** Cert Bot publishes with confirmation and a time limit, as Domain Verifier does, and logs a failure. There is no store of unsent reports, since they are repeated within 30 minutes.

**The state is part of the domain response,** as an optional `certificate: { "state", "expires_at" }`. The dashboard already loads the list, so it needs no other request. While a state is `issuing`, the page loads the list again every 10 seconds.

**The queue `certificate-state` is durable,** so reports wait while the Management API is down. Both services create the exchange `certificate.state.changed`, so either can start first.

## Risks / Trade-offs

- **Cert Bot is down:** a new domain shows "Issuing certificate" for as long as that lasts. → The state is still true, and the operator has to notice from Cert Bot itself. A time limit in the API would be the guessing this design avoids.
- **Short errors look serious:** because the time for the next attempt isn't read, three errors within about 90 seconds end an order. The owner then sees "No certificate" until the next check, up to 30 minutes later. → The text says that we keep trying. Fixing the retry time makes this rare.
- **The label can disappear a moment too early,** because the router may take up to 60 seconds to use a new certificate. → Usually it is told at once.
- **After the update,** domains that have a certificate show "Issuing certificate" until their next check, up to 30 minutes. → Accepted, as there are no customers yet.

## Migration Plan

The migration adds two empty columns, so the previous version of the API keeps working with them. The services can be updated in any order: a report without a queue is dropped and repeated, and a missing `certificate` field shows nothing on the page.
