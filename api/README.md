# api

The dashboard's backend. It owns workspaces, members, invitations, domains, plans, notifications and the user's view of their routes (PostgreSQL), plus route search (Elasticsearch). Route writes go to `click-router-api` and analytics reads go to `click-aggregator-api`. An outbox publishes events (search indexing, notifications) to RabbitMQ in the same transaction as the change that caused them.

See [Architecture → Management path](../docs/develop/architecture.md#management-path) and [Management API](../docs/develop/management-api.md), which also covers [plans and entitlements](../docs/develop/management-api.md#plans): the API is the only place they are enforced.

## Run

From the repository root, with the stack's databases running:

```bash
cargo run  -p api
cargo test -p api
```

It listens on 8080 (published as 8090 in compose). Swagger UI is at `/swagger-ui`. Migrations in `migrations/` run on startup.

## Config

`config/default.toml` → `config/<APP_RUN_MODE>.toml` → `config/local.toml` → `APP__SECTION__KEY` environment variables.

| Section | Purpose |
|---|---|
| `database` | PostgreSQL |
| `jwt` | Issuer, audience and JWKS URL of the OIDC provider |
| `click_router`, `click_aggregator`, `route_verifier`, `domain_verifier` | Internal service URLs |
| `elasticsearch` | Route search index |
| `minio` | Object storage for QR logos, favicons and templates |
| `rabbitmq` | Outbox publishing, status consumers, notification queues |
| `shared_domains` | Domains every workspace can shorten under |
| `email` | `provider` is `smtp` or `ses` (the default when unset). Any other value stops the service at startup |
| `terms` | `version` of the Terms that users must accept, a date such as `2027-01-15`. Empty, the default, asks nobody. Any other value stops the service at startup. See [Terms and policies](../docs/operate/deployment.md#terms-and-policies) |
| `billing.polar` | Paid plans through Polar. Billing is off while this section is absent |

## Several copies

Any number of copies can run. Only one of them processes the outbox: the one that holds a PostgreSQL advisory lock. The others try to get it every 2 seconds. They take over within seconds after that copy stops or crashes, and within a minute after it is cut off from the database. The change it was working on may then be applied twice.

- **Connect directly to PostgreSQL.** The lock belongs to a connection, so a pooler that shares connections between clients, such as PgBouncer in transaction mode, breaks it.
- **Count one connection more** per copy than `database.max_connections`. The lock's connection is called `shortas-outbox` in `pg_stat_activity`.

Tests of the lock, the repositories and the search index need a PostgreSQL and an Elasticsearch or OpenSearch that they may change:

```bash
export TEST_DATABASE_URL=postgres://user:password@localhost:5432/test TEST_SEARCH_URL=http://localhost:9200
cargo test -p api -- --ignored repositories outbox_worker infrastructure::search
```

## Search index

The search index needs no backup. The copy that processes the outbox checks it every minute, and fills it from PostgreSQL if it is missing or incomplete. That takes about a minute for 100,000 links. Until then, search finds only some of them, and everything else works.

The index notes in its mapping (`_meta`) whether it is complete. **To rebuild it, delete the index.** An index from before this was added is filled once more after the update.

## Billing

Users can pay for a plan through [Polar](https://polar.sh), which is the merchant of record and so handles VAT and sales tax. Billing stays off unless `billing.polar` is configured. While it is off, the billing endpoints don't exist, the dashboard shows no billing controls, and only admins set plans, as on a self-hosted install.

```toml
[billing.polar]
api_url = "https://api.polar.sh"          # https://sandbox-api.polar.sh for the sandbox
success_url = "https://app.example.com/settings?checkout={CHECKOUT_ID}"
[billing.polar.products]
pro = "<Polar product id>"                # plan key -> product; only these can be bought
agency = "<Polar product id>"
```

Keep the secrets in the environment: `APP__BILLING__POLAR__ACCESS_TOKEN` (an organization access token) and `APP__BILLING__POLAR__WEBHOOK_SECRET`. Billing counts as configured only when the access token is non-empty, so a deployment can pass every variable, empty, and leave billing off. An empty product id links no plan.

For the local stack (`infra/custom`), put `POLAR_ACCESS_TOKEN`, `POLAR_WEBHOOK_SECRET`, `POLAR_PRO_PRODUCT_ID` and `POLAR_AGENCY_PRODUCT_ID` from a Polar sandbox organization in `infra/custom/.env`. The API and `billing-sync` then use the sandbox. Polar can't deliver webhooks to localhost, but the dashboard syncs on its own when you return from checkout.

In Polar, add a webhook endpoint at `https://<api host>/api/v1/billing/polar/webhook` that sends the `subscription.*` events and `customer.state_changed`. Deliveries are signature-checked, so the endpoint sits outside JWT auth.

The endpoints are:

| Endpoint | Auth | Purpose |
|---|---|---|
| `POST /api/v1/billing/checkout` `{ "plan": "pro" }` | user | Returns `{ url }` of a Polar checkout. 409 if a subscription already gives access (such a user changes plan in the portal), 422 if the plan can't be bought |
| `POST /api/v1/billing/portal` | user | Returns `{ url }` of Polar's customer portal, where users change plan, cancel and get invoices. It leads back to the page of `success_url`, with `?billing=return`. 404 if the user never subscribed |
| `POST /api/v1/billing/polar/webhook` | signature | Polar's webhook |
| `GET /api/v1/user/plan[?sync=1]` | user | Includes a `billing` block. `sync=1` re-reads the subscription from Polar, at most every few seconds per user |

`billing.purchasable` lists the plans that can be bought, the cheapest first; the order is set when the API starts. The dashboard offers those after the user's own as upgrades. How a change between them is charged is [set in Polar](../docs/operate/deployment.md#paid-plans).

Each webhook re-reads the user's subscriptions from Polar and applies the current state. The user stays on the linked plan while the subscription is `active` (including when it's cancelled at period end), `trialing` or `past_due`, and returns to the default plan otherwise. So duplicate and out-of-order deliveries change nothing. The subscription sets the plan even if an admin changed it, so use a grant for a lasting override. Plan changes go through the usual reconcile, which suspends or restores resources. The `billing-sync` worker re-syncs open subscriptions daily in case a webhook was missed.
