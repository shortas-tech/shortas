# Design

## Context

See proposal.md for motivation.

- `build_email_sender` selects the sender for both the API and the notification worker. Its `match` sends every value except `smtp` to SES.
- Only the worker sends email. For `workspace.invite_created` it sends the email first and then stores the in-app notification. If either fails, the whole event is retried 30 seconds later.
- The limit of 5 retries never applies. The worker compares it with the length of RabbitMQ's `x-death` header, but RabbitMQ keeps one entry per queue and reason and increments that entry's `count`, so the length stays at 2. In a test with a shorter delay, 15 identical emails went out in 25 seconds.
- The worker loads its settings with `Settings::new`, which runs the API's checks, including the required domain TXT secret. Only the API is given that secret, so the worker exits at startup.
- `NotificationEvent` already has an `idempotency_key` (the outbox message id) and `occurred_at`. Both survive retries, and the worker uses neither.
- Keycloak has its own mailer, set up from the same `SMTP_*` variables with STARTTLS hardcoded.
- Resend's documentation (read 2026-12-11) gives `smtp.resend.com`, user `resend`, the API key as password, STARTTLS on 25, 587 and 2587, and implicit TLS on 465 and 2465. It keeps idempotency keys for 24 hours. Its API rejects a reused key whose payload differs; the SMTP page does not say what happens there.

## Goals / Non-Goals

**Goals:**
- One set of credentials covers both the worker and Keycloak.
- A retry is never rejected because the email differs from the first attempt.

**Non-Goals:**
- Exactly-once delivery. Duplicate protection depends on the provider.
- Changing the worker's queues or channel order.

## Decisions

### SMTP, not Resend's HTTP API
Keycloak's mail setup is SMTP, so the API would add a second integration without removing the first. What the API adds (tags, scheduling, documented webhooks) is out of scope. If delivery tracking is wanted later, a new sender can be added behind the same interface.

### No `resend` provider value
A `resend` value that filled in the host and username would save a few lines of settings, but Keycloak would still need them spelled out. Documentation is enough, and the startup error catches people who try it.

### Validate the provider where the sender is built
`build_email_sender` matches `smtp` and `ses` explicitly and returns an error otherwise. Both services call it at startup and pass its errors up. An enum in the settings would also work, but the plain string keeps the error message under our control. The default stays `ses`, because AWS deployments rely on it.

### Pass a message struct to the sender
The `send` method takes three strings today. Adding a key and a date would make five positional arguments, so it takes one struct instead: recipient, subject, HTML body, idempotency key and date. The worker is the only caller.

### Use the event's key as it is
The outbox message id is unique per event, and each event produces at most one email, so the key needs no prefix. A UUID is well under Resend's 256-character limit.

### Always add the header over SMTP
Mail servers pass unknown headers through, so detecting Resend by hostname would add a branch for no gain. The SES sender ignores the key and the date, since it has no equivalent.

### Fix `Date` to the event time
The mail library otherwise stamps the current time, so each attempt would differ. If Resend compared the whole message, it would reject the retry. The worker would then never reach the in-app step, and the event would end in the dead queue. Using `occurred_at` makes attempts identical whatever Resend compares.

Alternative considered: store the in-app notification first. That only moves the problem, because a failed email would then duplicate the in-app notification.

### Load the worker's settings without the API's checks
`Settings::load_unvalidated` exists for workers that read only some sections. The worker's own sections are checked when it connects and builds the email sender. Giving the worker the TXT secret instead would touch every deployment file and hand a secret to a service that doesn't use it.

### Count rejections from the main queue
The number of failed attempts is the `count` of the `x-death` entry whose queue is the main queue and whose reason is `rejected`. The limit is checked after a failed attempt, not on arrival: the message goes to the dead queue as soon as the last retry fails, without waiting another delay, and `notifications_max_retries` means retries after the first attempt.

## Risks / Trade-offs

- [Resend may answer a duplicate over SMTP with an error rather than accepting it, which would block the in-app step] → Task 5.2 tests this against a real account before the change is considered complete. If it errors, stop and revisit this design.
- [A template or a recipient's address changes between attempts, so the message differs under the same key] → Rare within the retry window of a few minutes. If Resend rejects it, the event ends in the dead queue, where it can be inspected.
- [An event replayed from the dead queue more than 24 hours later is sent again] → Accepted; a replay is a manual action.
- [`Date` is in the past when the queue is backed up] → Accurate for the event, and harmless for short delays.
- [A deployment with a mistyped or empty provider stops starting] → Intended. The error names the supported values.
- [Notifications that have been retrying for a long time are still queued when this is deployed] → They get one more attempt, then go to the dead queue if it fails.
- [Resend's free plan allows 100 emails a day, shared by invitations and password resets] → Documented.

## Migration Plan

1. Verify the sending domain in Resend and create an API key.
2. Check that `EMAIL_PROVIDER` is `smtp` or `ses` in existing env files.
3. Set the `SMTP_*` values and `EMAIL_FROM_ADDRESS`. On the HA tier, do so in both `.env.app` and `.env.platform`.
4. Redeploy. `keycloak-realm-setup` applies the settings to Keycloak on start.

To roll back, restore the previous env values and image tag. No data changes.
