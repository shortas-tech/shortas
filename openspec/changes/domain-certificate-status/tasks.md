# Tasks

## 1. Management API

- [ ] 1.1 Add the migration with `certificate_expires_at` and `certificate_failed_at` on `route_domains`, and a repository method that applies a report by domain name. Verify against a real PostgreSQL: `issued` clears a failure, `failed` keeps the expiry, an unknown name changes nothing, and updating a domain keeps both values.
- [ ] 1.2 Return `certificate` with the domain, worked out from the two values. Verify with a unit test of every scenario of "Domain responses carry the certificate state", and that no response for a domain calls another service for it.
- [ ] 1.3 Consume `certificate.state.changed` from the durable queue `certificate-state`, with settings and defaults for both names. Verify with unit tests that a database error requeues the message, an unreadable message is dropped, and an unknown name is acknowledged.
- [ ] 1.4 Document the field in `docs/develop/management-api.md`; `python3 .github/scripts/check-docs.py` passes.

## 2. Cert Bot

- [ ] 2.1 Add a publisher with confirmation, a time limit and reconnecting, and a setting for the exchange in every config file. Verify that Cert Bot starts, issues and stops within its time limit while RabbitMQ is down.
- [ ] 2.2 Report when an order ends: `issued` with the expiry read from the certificate, `failed` wherever an order is given up. Verify with tests for a stored certificate, a refused order, a refused authorization and the last failed attempt, and that a publishing error leaves the order as it is.
- [ ] 2.3 Report an existing certificate for every verified domain. Verify with tests that one that isn't due for renewal is reported without an order, one that is due is reported and ordered, and a domain without one is only ordered.
- [ ] 2.4 Update the exchange table, the section on certificates and the drawing `custom-domain.svg` in the architecture documentation; `check-docs.py` passes.

## 3. Dashboard and guide

- [ ] 3.1 Show the three states with their texts on the Domains page. Verify with a test per state, for `valid`, and for a response without the field.
- [ ] 3.2 Load the list again every 10 seconds while a domain is `issuing`. Verify with a test that it stops once none is, and that an open dialog, opened DNS instructions and the search stay as they are.
- [ ] 3.3 Look at the page in a browser in each state, on a wide and a narrow screen.
- [ ] 3.4 Explain the three states in the guide's `domains.md`; the guide builds and its tests pass.

## 4. Together

- [ ] 4.1 Run Cert Bot, Management API, Click Router API, RabbitMQ and their databases with a local test certificate authority (Pebble) and a dummy address, apart from the running local stack. Verify that a domain goes from `issuing` to `valid`, that a refused one becomes `failed` and later `valid`, and that a report lost while RabbitMQ is down is made up for at the next check.
- [ ] 4.2 Run all tests and checks of the changed parts.
