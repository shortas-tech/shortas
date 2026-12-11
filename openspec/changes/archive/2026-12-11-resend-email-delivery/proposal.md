# Proposal

## Why

Self-hosted deployments need a real email provider, and we want that to be Resend. The existing SMTP sender should already work with it, but nothing documents the settings, a mistyped provider silently falls back to AWS SES, and a retried notification can send the same email several times. Testing also showed that the notification worker cannot start as deployed, and that a notification that keeps failing is retried forever, so no provider works reliably today.

## What Changes

- Document Resend as an email provider, over SMTP, in the Hetzner env examples and the deployment docs. The same settings serve Shortas notifications and Keycloak emails (password reset).
- **BREAKING**: refuse to start when `email.provider` is set to anything other than `smtp` or `ses`. Today every other value, including `resend` and an empty string, selects SES. Leaving it unset still selects SES.
- Send a stable idempotency key with each notification email over SMTP, so that Resend can drop repeats when a notification is retried.
- Fix the notification worker's startup: it no longer requires the API's domain TXT secret, which it doesn't use and which no deployment gives it.
- Fix the retry limit: a notification that keeps failing moves to the dead queue after `notifications_max_retries` retries, instead of being retried (and emailed) every 30 seconds forever.

Out of scope:

- Resend's HTTP API, and its tags, templates, scheduling and batches.
- Delivery tracking: webhooks, bounce and complaint handling, delivery status in the dashboard.
- Duplicate protection for SES, for other SMTP providers, or for emails Keycloak sends.

## Capabilities

### New Capabilities

- `email-delivery`: how Shortas selects an email provider and hands outgoing notification emails to it, including retries and when it gives up.

### Modified Capabilities

None.

## Impact

- `api`: the email module (provider selection, sender interface, SMTP and SES senders).
- `workers/notification-worker`: passes the event's key and time to the sender, loads its settings without the API's checks, and counts retries correctly.
- `infra/hetzner`, `infra/hetzner-budget`: env examples. No compose changes; the variables are already wired to the API, the worker and Keycloak.
- `docs/deployment`, and the `api` and `notification-worker` READMEs.
- Operators need a Resend account, a verified sending domain and an API key. No new code dependencies.
- AWS deployments do not set a provider and are unaffected.
