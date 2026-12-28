# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- Most camelCase names come from `#[serde(rename_all = "camelCase")]` on types in `api/src/application/dto`, `domain/entities`, `domain/traits` and the controllers. The Rust fields are already in snake_case, so removing the attribute is enough there.
- Some names are written by hand: query parameters, `camel_key` in `conversion_stats.rs`, field names in validation errors (`domain/entities/conversion.rs`, `conversion_service.rs`), and the JSON of audit entries (`admin_repo.rs`, `plan_repo.rs`).
- Some camelCase is not part of a customer-facing API and looks the same in the code. See decision 2.
- serde ignores unknown fields unless told otherwise. An optional field with a forgotten rename is dropped without an error.
- `/stats/*` and `/clickstream` treat a missing `workspaceId` as "all my routes", so a forgotten rename there would silently widen the answer.

## Goals / Non-Goals

**Goals:**
- A name that was missed makes a test or a request fail, instead of changing a result.
- One place decides which parameters a request knows, for the documentation and for the check.

**Non-Goals:**
- Accepting old and new names side by side. Nobody depends on the old ones.
- Changing paths, or the shape of requests and answers beyond the names.
- Refusing unknown fields in conversion events. They come from customers' pages, where extra fields do no harm. The old names count as unknown and are ignored there.

## Decisions

### 1. Rename the types, no conversion layer

The `rename_all = "camelCase"` attributes are removed. The TypeScript types and their uses are renamed too, so the UIs use the names of the API.

*Alternative:* convert names in a middleware or in the UIs' HTTP client. Less to change, but it can't tell names from data (`monthly_clicks`, currencies, customers' own keys), and every name would exist in two forms.

### 2. What keeps its names

| Kept | Why |
|---|---|
| `infrastructure/http_clients/click_router.rs`, including `to_camel_case` | The API of `click-router-api`, only between our services |
| RabbitMQ messages, and `ConversionRecord` in the event stream | Read by other services; ClickHouse reads `clickId` out of stored records |
| Stored routes: `policy_json`, `qr_settings_json` | Already in snake_case, and shared with the router's format |
| The page sizes of the workers' own APIs | Internal |
| `shortas.clickId()`, `shortas.track()` | Functions, which follow JavaScript's custom |
| Polar's webhook, MCP's `protocolVersion` | Defined by others |

`http_clients/click_aggregator.rs` and `domain_verifier.rs` read snake_case and write camelCase only for the dashboard. That attribute goes.

The value of `rejectedField` in a conversion record changes to the new names, because the event log shows it to customers. The field itself keeps its name.

### 3. Refusing unknown fields

Every type read from a request body gets `deny_unknown_fields`, including nested ones.

- serde doesn't support this together with `flatten`. `UpdateConversionDto`, the only request type that uses it, gets its fields written out.
- `Condition` is also read from the database, where old rules must keep parsing. It doesn't get the attribute. The check belongs to the request type around it.
- Types used for requests and answers alike, such as `RoutePropertiesDto`, contain fields that can only be read. They are split where the dashboard would otherwise have to send them back.
- The dashboard's route form sends back most of the route it loaded (`stripApiManagedFields` removes some). It will build the request from the fields that can be changed.

### 4. Unknown query parameters

The OpenAPI description generated from the router already lists the parameters of most requests. At startup a table is built from it, by method and path. A middleware on `/api/v1` looks up the matched path and refuses anything not listed. The parameters of the administration API are not described yet, so they are added.

This makes the description complete, because a parameter missing there doesn't work. The public API keeps its own list in `requests()`, which its guide test uses, and both share the code that refuses.

*Alternative:* a list on every router, like `KnownQuery` in the public API. In Salvo a middleware also applies to the routes below it, so `/routes` would impose its list on `/routes/{id}`.

### 5. Periods

`from` and `to` everywhere, as in conversions and the public API. Requests by day take dates, both included. Requests by hour, single clicks and the audit log take times. The description of each request says which. One function reads them and refuses what it can't read; today such a value is dropped and the answer covers all time. Click Aggregator's own parameters stay as they are.

### 6. One test for all names

A test walks through the generated OpenAPI description and fails for every field or parameter that isn't in snake_case, naming it and its request. It is written first and fails until the renaming is complete.

Answers built by hand with `json!` have no description. They are covered by the tests of their endpoints, and by a search for quoted camelCase names in `api/src`, whose remaining results must all be in the table of decision 2.

### 7. Audit entries

New entries store their details in snake_case. Old ones keep theirs: entries are never edited. The API reads only `name` out of them. The admin panel describes what an entry changed, so it reads both spellings.

## Risks / Trade-offs

- **A name is missed in a UI and a value is quietly `undefined`.** → `tsc` finds typed uses. Tests use fixtures, which could keep old names and still pass, so fixtures get the API's types, and the main pages are checked against the local stack.
- **An internal message is renamed by mistake, and services stop understanding each other.** → The table in decision 2, the services' existing tests, and an end-to-end run: create a route, open it, report a conversion.
- **Refusing unknown fields breaks a request of the UIs that sent too much.** → Every form is submitted once against the local stack.
- **Pages with an old script keep sending old names until their cache expires.** → No customers have installed one yet.

## Migration Plan

1. Deploy the API, dashboard, admin panel and Click Router together. Between them, requests fail with 400.
2. Reload open dashboard tabs.
3. To go back, deploy the previous versions of all four. No data has to be converted.
