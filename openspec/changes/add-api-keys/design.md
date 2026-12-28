# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- `JwtAuth` (`api/src/presentation/middleware/auth.rs`) guards both `/api/v1` and `/mcp`. It puts a `UserProfile` in the depot, and every handler works from its user ID. It also refuses blocked users and those who haven't accepted the Terms.
- Access follows the user, not a workspace. The workspace arrives as a query parameter, a path segment, `properties.workspaceId` in a body, or not at all: requests for one link take only its ID.
- Without `workspaceId`, lists and statistics cover the caller's own links in all workspaces.
- An edit can move a link to another workspace, or out of its workspace.
- Two identity providers are in use, Keycloak and Cognito. MCP sign-in works only with Keycloak today.
- Conversion secrets are already stored as SHA-256 hashes of random strings (`domain/entities/conversion.rs`).
- There are no live customers, so nothing has to be migrated.

## Goals / Non-Goals

**Goals:**
- A request that nobody thought about refuses keys.
- Confinement to the workspace is decided in one place, not in each handler.
- The dashboard's requests behave exactly as before.

**Non-Goals:**
- A second set of endpoints or a new API version.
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

### 3. Sign-in

`JwtAuth` recognises the prefix and hands over to a new `ApiKeyService`. On success the depot gets the same `UserProfile` as before, plus an `ApiKeyScope` with key ID, workspace and permission.

- **Roles are always empty,** so a key of a system administrator isn't an administrator.
- **Email and name** come from the `users` table.
- **`touch_user_directory` is skipped.** It stores whether the user is an administrator, and a key would overwrite that with "no".
- **Blocked users and Terms** use the same two checks as tokens.
- **`/mcp` refuses keys** with its usual 401. It shares the middleware, so this is a setting of its instance.

A failed key answers 401 with one message, whatever the reason. Only the ID is logged, never the key.

### 4. One table of public requests

`public_api.rs` holds the list: method, path, and where the workspace is found. A middleware after sign-in uses it for requests with a key and does nothing for others. In order:

1. Is the request in the table? If not, 403 `API_KEY_NOT_ALLOWED`.
2. Does it write, with a read-only key? 403 `API_KEY_READ_ONLY`.
3. Is the person still a member, and not suspended by plan? If not, 401 or 402.
4. Does the workspace have `api`? If not, 402.
5. Confine the request, by the kind given in the table:

| Kind | Check |
|---|---|
| Workspace in the path | It must be the key's, otherwise 404 |
| `workspaceId` in the query | Added when missing. Another one answers 404 |
| `routeId` in the query | Also loads the link, which must be in the workspace |
| Link ID in the path | Loads the link, which must be in the workspace, otherwise 404 |
| In the body | The handler applies `ApiKeyScope`: it fills in the workspace and refuses another one |
| List of the user's things | The handler applies `ApiKeyScope`: workspaces and domains |

Only the last two kinds need code in handlers. A test sends a key for workspace A to every request in the table with something of workspace B, and fails for a request it has no case for.

*Alternative:* pass the scope through every service. It is the more thorough model, but changes the signature of nearly every service method, and a method that forgets it is open instead of closed.

### 5. What is public

| Subject | Requests |
|---|---|
| Links | `GET`, `POST` `/routes`; `GET`, `PUT`, `DELETE` `/routes/{id}`; `POST`, `DELETE` `/routes/bulk`; `GET` `/routes/search` |
| Statistics | `GET` `/clickstream` and `/clickstream/stats` with everything below it |
| Conversions | Everything below `/workspaces/{id}/conversions`, except `rotate-secret` |
| Domains | `GET` `/domains`, `/domains/{id}` |
| Workspace | `GET` `/workspaces`, `/workspaces/{id}`, `/workspaces/{id}/entitlements` |

Left out on purpose:
- **`PUT /routes/bulk`** checks the owner sent in the body, which is hard to confine. Programs can edit links one by one.
- **`/clickstream/routes/...` and `/clickstream/workspaces/...`** repeat what `stats` gives with a filter.
- **`rotate-secret`**, because a leaked key must not lead to new secrets. Creating a conversion does return its first secret.
- **Everything about people and money:** members, invitations, `users/search` (which finds other customers by email), billing and administration.

Handlers change in four ways when a key is used:
- `GET /domains` returns the domains of the workspace's Owner and the shared ones, because those are what its links can use. Today it returns the caller's own.
- `GET /clickstream` leaves out `ip`.
- An edit can't change or clear a link's workspace.
- Creating in bulk gives a link without a name a generated one, as creating a single one does. Today it doesn't. This applies to the dashboard too.

### 6. Who manages keys

`GET`, `POST` `/workspaces/{id}/api-keys`, `POST .../{key_id}/rotate` and `DELETE .../{key_id}`. None of them accepts a key.

- Members create keys for themselves. A Member can't change links, so their keys are read-only. If an Admin becomes a Member, the existing role checks already stop their key from writing.
- Only the creator rotates a key, because the answer shows the secret. Owners and Admins can revoke any.
- Creating needs the `api` entitlement. Listing and revoking don't, so keys can be cleaned up after a downgrade.
- `remove_member` deletes the person's keys in the same transaction. Otherwise an old key would work again if they came back.

The limit of 10 is checked in the transaction that inserts, under a lock on the membership row.

### 7. Allowance

The existing limiter gets a second bucket per person, `api:<user id>`, with the same size. All of a person's keys share it, so more keys don't mean more requests. `Retry-After` always says 60 seconds although a request is possible again after a fraction of one. It will give the real time, rounded up.

### 8. The entitlement

`api` is one more flag in `EntitlementKey`, checked with `require_workspace_flag`. Nothing is marked as suspended: the check runs on every request, so a downgrade and an upgrade work by themselves. The migration adds the value to the seeded plans only where it is missing. The preview of a plan edit counts who gains and loses `api`, like `mcp`.

### 9. Documentation

`ui/docs/src/content/docs/api.md` becomes a folder, and `/api/` stays the address of its first page:

| Page | Content |
|---|---|
| Getting started | Create a key, first request, address of the API |
| Keys | Permissions, expiry, rotation, keeping a key safe, what to do after a leak |
| Links, Statistics, Conversions, Domains and workspaces | Each request with fields, an example and its answer |
| Errors and limits | Codes, pages of lists, allowance |

The API's address differs per environment, so it is filled in from `env.js` as text, and examples use `$SHORTAS_API` and `$SHORTAS_KEY`.

Each request is written as `` `GET /api/v1/routes` `` in a heading. A Rust test compares these headings with the table of decision 4, in both directions, and runs for changes to either side.

*Alternative:* generate the pages from the OpenAPI document. It would need curated descriptions in the code, and its present ones are written for us, not for customers.

`docs/develop/management-api.md` explains keys to developers and links to the guide for the requests.

## Risks / Trade-offs

- [A public request leaks another workspace's data] → Requests are closed unless listed, and one test tries every listed request across workspaces.
- [Someone puts a key in a web page, where it can be read] → The API allows browsers from any site, because the dashboard needs it. The guide says to use keys only on servers, and read-only keys are the default.
- [A person is disabled only in Keycloak or Cognito] → Their keys keep working. Blocking them in the admin panel stops them. `docs/operate/admin-panel.md` says so.
- [An employee leaves and an integration stops] → Expected with keys that belong to a person. The page shows who created each key. Workspace keys can be added later in the same table.
- [The allowance is counted per API instance] → As today. With several instances, a person may get more than 300 a minute.
- [Reading the key adds a query to each request] → One lookup by primary key, and only for requests with a key.
- [Links that belong to no workspace] → A key can't reach them. The dashboard and MCP always set one.

## Migration Plan

1. The migration adds the table and the values of `api`. It changes nothing for existing requests.
2. API, dashboard, guide and landing page are released from one commit, so the guide never describes keys that don't exist.

**Going back:** the earlier version ignores the table, but doesn't know the key `api`. Task 1.2 checks how it reads a plan that has it.
