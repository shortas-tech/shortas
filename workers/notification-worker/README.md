# notification-worker

Consumes notification events from RabbitMQ, renders the matching Handlebars templates from object storage, and delivers them in-app (a PostgreSQL row the dashboard shows) and by email. It has no HTTP port. It uses `api` as a library for repositories, email and storage.

Templates live in [`workers/notification-templates/`](../notification-templates). See [Development → Notification templates](https://shortas.work/development/#notification-templates) for their format.

## Delivery and retries

```
notifications (topic exchange, key = notification id)
   -> notifications queue -> worker --ok--> ack
                               |
                             fail -> notifications.retry (waits retry_delay)
                               |        -> back to the exchange
                               |
                             last retry failed -> notifications.dead
```

With the default of 5 retries, a notification is attempted 6 times in total. Messages in `notifications.dead` need manual inspection.

A retry repeats every channel, so an email that was already sent is sent again. Over SMTP, each attempt carries the same `Resend-Idempotency-Key` header, date and content, which lets [Resend](https://resend.com/docs/send-with-smtp) drop repeats for 24 hours. Other providers ignore the header and deliver every attempt.

## Run

```bash
cargo run  -p notification-worker
cargo test -p notification-worker
```

## Config

`config/default.toml` → `config/<APP_RUN_MODE>.toml` → `config/local.toml` → `APP__SECTION__KEY` environment variables (same loader as `api`).

| Section | Purpose |
|---|---|
| `database` | PostgreSQL (shared with `api`) |
| `minio` | Bucket the templates are read from |
| `rabbitmq` | Queue names, `notifications_retry_delay_ms` (30 s), `notifications_max_retries` (5) |
| `email` | `provider` is `smtp` or `ses` (the default when unset). Any other value stops the service at startup |
