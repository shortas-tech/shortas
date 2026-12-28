# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- The dashboard's endpoints under `/api/v1` send and accept the internal form of a link: `switch`, `terminal`, `policy`, and `properties` with `scripts`, `native` and `bundling`. Documenting it would freeze it.
- Their access follows the user, not a workspace. The workspace arrives in the query, the path, the body, or not at all, and an edit can move a link to another workspace.
- The MCP tools (`api/src/presentation/mcp`) already have a simple form of links and rules, all-or-nothing bulk creation that names every failing entry, and statistics by date range.
- Two identity providers are in use, Keycloak and Cognito. MCP sign-in works only with Keycloak today.
- Conversion secrets are already stored as SHA-256 hashes of random strings (`domain/entities/conversion.rs`).
- There are no live customers, so nothing has to be migrated.

## Goals / Non-Goals

**Goals:**
- Keys work nowhere but in the public API, without a check someone could forget.
- The public format can stay the same while the dashboard and the router change.
- Links, rules and statistics have one implementation for programs and AI assistants.

**Non-Goals:**
- Everything the dashboard can do.
- Moving the dashboard to the public API.
- Protection against someone who holds a valid key, beyond its workspace, permission and allowance.

## Decisions

### 1. API keys, not OAuth client credentials

Client credentials would need one client per customer in Keycloak and in Cognito, and a token refresh in every script. Keys live in our database and work the same with both providers. People who use an assistant already have OAuth through MCP.

### 2. Format and storage

A key is `shortas_<id>_<secret>`: a 16-character random ID and a 43-character random secret. It is sent as `Authorization: Bearer`, so clients need nothing special, and the prefix tells keys from tokens and lets secret scanners find them. Conversion secrets start with `sk_`, so the two can't be confused.

Table `api_keys`:

| Column | Notes |
|---|---|
| `id` | The public part, primary key |
| `workspace_id` | References the workspace, deleted with it |
| `user_id` | Who created it. No foreign key: `users` is only a directory filled from tokens |
| `name`, `can_write`, `created_at`, `expires_at` | `expires_at` is empty for keys without expiry |
| `secret_hash` | SHA-256. The secret is random and long, so a slow password hash would add only delay |
| `previous_secret_hash`, `previous_expires_at` | The secret before the last rotation |
| `last_used_at` | Written at most every 5 minutes per key |

Revoking deletes the row. Hashes are compared in constant time. Keys are read from the database on every request, by primary key and without a cache, so revoking works at once on every instance.

### 3. An API of its own

The public API is a separate router at `/public/v1` on the same host. Keys are checked only there, by a new `KeyAuth`. `JwtAuth` knows nothing about keys, so `/api/v1`, the administration and `/mcp` refuse them like any invalid token. Its only change is the message: at `/api/v1`, a value with the key prefix is told that keys belong to the public API. Tokens of signed-in users aren't accepted at `/public/v1`.

*Alternative:* let keys use the dashboard's endpoints, limited by a list and checked by a middleware. This was the first plan. It needs less new code, but freezes internal fields and has to find the workspace in five different places of a request.

`KeyAuth` checks in this order:

| Check | Answer |
|---|---|
| Key exists, secret matches, not expired | 401 `API_KEY_INVALID`, the same for every reason |
| Creator is blocked | 403 `ACCOUNT_SUSPENDED` |
| Creator hasn't accepted the Terms | 403 `TERMS_NOT_ACCEPTED` |
| Creator is a member | 401 `API_KEY_INVALID`, or 402 if the membership is suspended by plan |
| Workspace has `api` | 402 `UPGRADE_REQUIRED` |
| A read-only key makes a request other than `GET` | 403 `API_KEY_READ_ONLY` |

It then gives handlers a `KeyContext`: workspace, user ID and permission. It carries no roles of the identity provider and doesn't touch the user directory, which stores whether someone is an administrator. Only the key's ID is logged.

### 4. Staying in the workspace

No request has a parameter for the workspace, so none can name another one. Handlers take it from `KeyContext`. A link or conversion ID is loaded through one function that answers 404 unless it is in that workspace, even if the creator could open it in the dashboard. Creating and editing go through `RouteService`, which applies roles, plan limits and checks of destinations as before.

A test uses a key of workspace A with IDs of workspace B for every request that takes one, and fails for a request it has no case for.

### 5. Requests and format

| Subject | Requests |
|---|---|
| Routes | `GET`, `POST` `/routes`; `POST` `/routes/bulk`; `GET`, `PATCH`, `DELETE` `/routes/{id}` |
| Statistics | `GET` `/stats/summary`; `GET` `/stats/{breakdown}` with `geographic`, `devices`, `browsers`, `sources` or `route-performance` |
| Conversions | `GET` `/conversions`, `/conversions/{id}`, `/conversions/{id}/stats/summary` |
| Other | `GET` `/domains`, `/workspace` |

```json
{
  "destination": "https://example.com/spring-sale",
  "domain": "go.example.com",
  "path": "spring",
  "tags": ["newsletter"],
  "rules": [{ "countries": ["DE"], "destination": "https://example.com/de" }]
}
```

- **Names** of requests are those of the dashboard's API: `routes`, `stats`, `conversions`. Parameters and fields are in camel case as there: `routeId`, `pageSize`, `shortUrl`. A route's fields keep the simple form of the MCP tools (`destination`, `path`, `tags`, `rules`), because the internal one must not be frozen. `domain` is the host name, because it is easier to write than an ID. The limits of a workspace are named like the entitlements, such as `monthly_clicks`.
- **`PATCH`** changes only `destination`, `tags` and `rules`. An unknown field is refused with 400 that names it, so a typing mistake doesn't pass unnoticed.
- **Other routing** than plain or by rules, such as mirroring, can be read as `"rules": []` with `"routing": "other"`. Its rules can't be changed here.
- **Lists** have `page` and `pageSize` (20, at most 100) and answer `data` and `pagination`.
- **Dates** are UTC days, `from` and `to` included, 30 days by default and 366 at most. Statistics take `routeId` as a filter, and breakdowns `limit` (10, at most 100).
- **Errors** have `code` and `message` as in the dashboard's API. Bulk creation adds `entries` with the position of each failing link.

Additions to answers are not a breaking change, and the guide says so. Anything that breaks programs needs `/public/v2`.

The code that MCP and the public API share moves from `presentation/mcp` to `application/links`: the form of a link, rules, checks of path and destination, bulk creation and date ranges. Both keep only what is theirs: arguments and errors. The MCP tests must pass unchanged.

### 6. Who manages keys

`GET`, `POST` `/api/v1/workspaces/{id}/api-keys`, `POST .../{key_id}/rotate` and `DELETE .../{key_id}`. They belong to the dashboard's API, so keys can't use them.

- Members create keys for themselves. A Member can't change links, so their keys are read-only. If an Admin becomes a Member, the existing role checks already stop their key from writing.
- Only the creator rotates a key, because the answer shows the secret. Owners and Admins can revoke any.
- Creating needs the `api` entitlement. Listing and revoking don't, so keys can be cleaned up after a downgrade.
- `remove_member` deletes the person's keys in the same transaction. Otherwise an old key would work again if they came back.

The limit of 10 is checked in the transaction that inserts, under a lock on the membership row.

### 7. Allowance

The public router gets its own instance of the existing limiter, with the same size and one bucket per person. All of a person's keys share it, so more keys don't mean more requests. `Retry-After` always says 60 seconds although a request is possible again after a fraction of one. It will give the real time, rounded up, for the dashboard too.

### 8. The entitlement

`api` is one more flag in `EntitlementKey`, checked in `KeyAuth` with `require_workspace_flag`. Nothing is marked as suspended: the check runs on every request, so a downgrade and an upgrade work by themselves. The migration adds the value to the seeded plans only where it is missing. The preview of a plan edit counts who gains and loses `api`, like `mcp`.

### 9. Documentation

`ui/docs/src/content/docs/api.md` becomes a folder, and `/api/` stays the address of its first page:

| Page | Content |
|---|---|
| Getting started | Create a key, first request, address of the API |
| Keys | Permissions, expiry, rotation, keeping a key safe, what to do after a leak |
| Routes, Statistics, Conversions, Domains and workspace | Each request with fields, an example and its answer |
| Errors and limits | Codes, pages of lists, allowance |

The API's address differs per environment, so it is filled in from `env.js` as text, and examples use `$SHORTAS_API` and `$SHORTAS_KEY`.

Each request is written as `` `GET /public/v1/routes` `` in a heading. The router is built from a list of requests, and a Rust test compares it with these headings, in both directions. It runs for changes to either side.

*Alternative:* generate the pages from the OpenAPI document. It would need curated descriptions in the code, and its present ones are written for us, not for customers.

`docs/develop/management-api.md` explains keys to developers and links to the guide for the requests.

## Risks / Trade-offs

- [A public request leaks another workspace's data] → No request can name a workspace, IDs are loaded in one place, and one test tries every request across workspaces.
- [Moving code out of the MCP server breaks its tools] → It moves first, on its own, with the MCP tests unchanged.
- [The first version lacks something customers need] → Requests and fields can be added at any time. Taking them away can't.
- [A program repeats a creation after a lost answer and gets two links] → With its own `path`, the second attempt answers 409. The guide recommends that for programs that retry.
- [Someone puts a key in a web page, where it can be read] → `/public/v1` sends no permission for browsers from other sites (CORS), so it fails in development already. The guide says to use keys only on servers, and read-only is the default.
- [A person is disabled only in Keycloak or Cognito] → Their keys keep working. Blocking them in the admin panel stops them. `docs/operate/admin-panel.md` says so.
- [An employee leaves and an integration stops] → Expected with keys that belong to a person. The page shows who created each key. Workspace keys can be added later in the same table.
- [The allowance is counted per API instance] → As today. With several instances, a person may get more than 300 a minute.
- [Checking the key, membership and plan costs queries on each request] → They are lookups by key in PostgreSQL, and only in the public API.
- [Links that belong to no workspace] → A key can't reach them. The dashboard and MCP always set one.

## Migration Plan

1. The migration adds the table and the values of `api`. It changes nothing for existing requests.
2. API, dashboard, guide and landing page are released from one commit, so the guide never describes keys that don't exist.

**Going back:** the earlier version doesn't start while the database lists a migration it doesn't have. That is true for every release with a migration, not only this one. Before starting it:

```sql
DELETE FROM _sqlx_migrations WHERE version >= 20240120000000;
```

It then starts, doesn't use the table, and skips the unknown key `api` with a warning. The migrations can run again later without harm. One thing is lost: saving a plan in the admin panel rewrites all its values, so a plan edited in the meantime loses `api` and has to get it back by hand.
