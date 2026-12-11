# Tasks

## 1. Provider selection

- [x] 1.1 Make `build_email_sender` accept only `smtp` and `ses` and return an error that names the value and lists both. Verify with unit tests for `smtp`, `ses`, `resend` and an empty string, plus one that the default settings still select `ses`
- [x] 1.2 Update the `email` row in the `api` and `notification-worker` READMEs with the accepted values and the startup error. Verify the text matches the behavior from 1.1

## 2. Idempotent notification emails

- [x] 2.1 Change the `EmailSender` interface to take one message struct (recipient, subject, HTML body, idempotency key, date) and update both senders, the worker and the existing tests. Verify `cargo test -p api` and `cargo test -p notification-worker` pass
- [x] 2.2 Make the SMTP sender add `Resend-Idempotency-Key` and set `Date` from the message. Extend the fake SMTP server to capture the message, and verify with tests that the header and date are present and that sending the same message twice produces identical content
- [x] 2.3 Pass the event's `idempotency_key` and `occurred_at` from the worker. Verify with a worker test that delivering one event twice gives the sender the same key and date, and that two events give different keys
- [x] 2.4 Describe the key, and that only Resend acts on it, under "Delivery and retries" in the `notification-worker` README. Verify it matches the spec

## 3. Resend documentation

- [x] 3.1 Add the Resend values as a commented example to `infra/hetzner-budget/.env.example`, `infra/hetzner/.env.app.example` and `infra/hetzner/.env.platform.example`, using port 587, with 2587 as the fallback. Verify the variable names match the compose files
- [x] 3.2 Extend the Email entry in `docs/deployment/index.md`: verify a domain, create an API key, set the values, keep `EMAIL_PROVIDER=smtp`, set both env files on the HA tier, and note the free plan's 100 emails a day and 3,000 a month. Verify every step against Resend's current docs

## 4. Notification worker fixes

- [x] 4.1 Load the worker's settings with `Settings::load_unvalidated`. Verify with a test that the worker's production config loads without a domain TXT secret, and by starting the worker without one
- [x] 4.2 Count failed attempts from the `count` of the main queue's `rejected` entry in `x-death`, and move the event to the dead queue when the last retry fails. Verify with unit tests for the count and against a real RabbitMQ that a failing event is attempted 6 times and ends in the dead queue
- [x] 4.3 Correct the retry description in the `notification-worker` README and in the queue topology comment. Verify both match the spec

## 5. Integration checks

- [x] 5.1 Run the local stack, invite a user and verify in MailHog that the email arrives with the idempotency header and the event's date
- [x] 5.2 With a real Resend account (needs an API key and a verified domain), send one message twice with the same key through the SMTP sender. Verify that one email arrives and that the second send returns success. If it returns an error, stop and revisit the design
- [x] 5.3 With the same account, verify that a workspace invitation and a Keycloak password reset both arrive
