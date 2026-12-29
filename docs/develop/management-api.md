# Management API

How the API behaves beyond what Swagger shows: plans, administration, blocks, reviews, the audit log and conversion figures. Customers use the [public API](#public-api). Locally the API runs at `http://localhost:8090`.

Endpoints are generated from the code and always current:

- Swagger UI: `/swagger-ui`
- OpenAPI spec: `/api-doc/openapi.json`

## Authentication

Send an OIDC access token from Keycloak (local, Hetzner) or Cognito (AWS) as `Authorization: Bearer <token>`. On Cognito the API accepts only access tokens issued to the dashboard or admin panel app clients; ID tokens are refused. Everything under `/api/v1` requires a token and is rate-limited. The exceptions are the health checks, the list of shared domains, and the invitation preview linked from invite emails.

## Endpoint groups

All paths are under `/api/v1`.

| Group | Covers |
|---|---|
| `domains` | Custom domains, DNS instructions, verification, shared domains |
| `workspaces` | Workspaces, members and roles, invitations |
| `workspaces/{workspace_id}/routes` | Create, edit, move, delete and search short links, one or several at once; QR settings |
| `workspaces/{workspace_id}/stats` | Click statistics: totals, time series, geography, devices, sources, top routes and destinations |
| `workspaces/{workspace_id}/clickstream` | Single clicks |
| `workspaces/{workspace_id}/counters` | How many routes, blocked routes and members the workspace has |
| `workspaces/{workspace_id}/conversions` | Conversions: definition, lifecycle, keys and statistics |
| `workspaces/{workspace_id}/api-keys` | Keys for the public API: create, list, rotate, revoke |
| `invitations` | Accept or decline an invitation |
| `notifications` | In-app notification list and read state |
| `certificates` | TLS certificates issued for your domains |
| `user`, `users` | Your profile and onboarding; user search for invites |
| `user/plan`, `workspaces/{workspace_id}/entitlements` | Plans: what your plan allows, swapping suspended resources |
| `admin` | System administration: plans, users, routes, blocks and the audit log ([Administration](#administration)) |

Health endpoints live outside `/api/v1`:

| Address | Answers |
|---|---|
| `/health`, `/health/live` | Whether the process is alive |
| `/health/ready` | Whether to send requests here. Fails with 503 once the API was asked to stop, and never because of another service: all copies share those. |
| `/health/dependencies` | Whether the database, search, storage and Click Router API answer. 503 if any doesn't. For people and alerts, not for load balancers. |

## Routes and workspaces

Every route belongs to exactly one workspace, and requests for routes, clicks and statistics name it in their path. No answer covers several workspaces.

- **Access.** Members can read. The Owner and Admins can change routes. Someone who isn't a member gets 403.
- **Routes of another workspace** are answered with 404, also when the caller could reach them there. When routes are created or deleted together, that is all of them or none.
- **Owner.** A new route belongs to the workspace's Owner, whoever creates it. `workspace_id` in the properties of a request is refused; in answers it says where the route is.

`POST workspaces/{workspace_id}/routes/{route_id}/move` with `{ "workspace_id": "<target>" }` moves a route:

- The caller has to be Owner or Admin in both workspaces (403), and both need the same Owner (400). While the plan suspends either of them the answer is 402.
- Link, destination and Owner stay the same. The target's conversions cover the route from then on, and conversions of the former workspace that listed it no longer do.
- A route's statistics include its clicks from before the move. A workspace's totals count each click in the workspace the route was in when it was clicked.

`DELETE workspaces/{workspace_id}` answers 409 while the workspace has routes, blocked and suspended ones included. The message says how many. Move or delete them first.

## Domains

A domain that is verified and not shared carries `certificate`, which is `{ "state", "expires_at" }`. `expires_at` is absent until a certificate was reported.

| `state` | Means |
|---|---|
| `issuing` | Nothing was reported yet. Usually takes a minute or two after the domain is verified |
| `valid` | Browsers accept the domain |
| `failed` | There is no certificate, and issuing one failed. Cert Bot tries again after the next check of the domain |
| `expired` | The last certificate ran out and wasn't renewed |

It is what Cert Bot last [reported](architecture.md#certificates). A renewal that fails while the certificate is still good leaves it `valid`.

## Format

- Parameters and fields are named in snake_case, such as `workspace_id`. Values keep their own spelling, such as `Active`.
- A parameter or a field of the body that a request doesn't have is refused with 400 and named, so that a typing mistake can't widen a filter or lose a value.
- Periods are always `from` and `to`. They are UTC days (`2026-12-01`, both included), or RFC 3339 times for hourly figures, single clicks and the audit log. Swagger says which. A value that can't be read is refused.

## Blocked links

A link stops redirecting when it is blocked, for one of these reasons:

- **A safety check** found one of its destinations on the threat list. `status` is `Blocked` and `block_reason` names the threat type, such as `MALWARE` or `SOCIAL_ENGINEERING`.
- **A system administrator** blocked it, or blocked the Owner of its workspace. `admin_blocked` is `true`. The administrator's reason is not shown.
- **The Owner's plan** allows fewer links. `suspended_by_plan` is `true`.

Only a system administrator can lift a block. There is no unblock endpoint for link owners, and `status` sent in an edit is ignored. A blocked link can still be edited and deleted.

## Plans

Each user has one plan. A plan sets a value for each **entitlement**: a flag (`conversions`, `mcp`, `api`) or a limit (`custom_domains`, `workspaces`, `workspace_members`; `null` means unlimited). An admin can give a user a **grant** that replaces the plan's value for one key, more or less generous. New users get the default plan. Prices here are only shown to people. What is charged is set in Polar: see [Billing](../../api/README.md#billing).

Entitlements follow the owner: inside a workspace, its Owner's plan applies, whoever is acting. The exception is `mcp`, use of the [MCP server](../../ui/docs/src/content/docs/ai-assistants.md): it follows the plan of the user calling it, whichever workspace the call acts in. `api`, use of the public API with keys, follows the Owner like the rest, whoever created the key. A domain uses its owner's plan. Your personal workspace and shared domains never count toward a limit.

| Method | Path | Who | Does |
|---|---|---|---|
| `GET` | `user/plan` | You | Your plan, entitlements after grants, and usage of `custom_domains` and `workspaces` |
| `GET` | `workspaces/{workspace_id}/entitlements` | Members | The Owner's entitlements, whether the workspace is suspended, and member usage |
| `POST` | `domains/{id}/swap` | Domain owner | Make this suspended domain active in place of `{ "with": "<active domain id>" }` |
| `POST` | `workspaces/{workspace_id}/routes/{route_id}/swap` | Owner | Make this suspended route active in place of `{ "with": "<active route id>" }`, which can be in another workspace of yours |
| `POST` | `workspaces/{workspace_id}/swap` | Owner | Make this suspended workspace active in place of `{ "with": "<active workspace id>" }` |
| `POST` | `workspaces/{workspace_id}/members/{user_id}/swap` | Owner | Restore this member in place of `{ "with": "<active member's user id>" }` |

An action the plan does not allow fails with **402** and a body that names the entitlement:

```json
{
  "code": "UPGRADE_REQUIRED",
  "message": "The plan's 'custom_domains' limit (1) is reached (1 in use)",
  "entitlement": { "key": "custom_domains", "value": 1, "usage": 1 }
}
```

`usage` is present for limits. Members plus pending invitations count toward `workspace_members`.

When a plan or grant shrinks, what no longer fits is **suspended by plan** within a few minutes; the oldest resources stay active and a swap changes which. Nothing the user set is changed, so an upgrade restores exactly what was suspended:

- A suspended domain's links are served as blocked.
- A suspended workspace is read-only; its links keep working, and its Owner can still delete it once it has no routes. To move or delete those, swap it or upgrade first.
- A suspended member has no access; opening the workspace returns 402.
- Without `conversions`, conversions keep their status but act as paused (`suspended_by_plan: true`), and links stop adding click IDs.

Domains, workspaces, members and conversions carry `suspended_by_plan`; the workspace list also says whether your own membership is suspended (`membership_suspended`).

### Plan administration

For system administrators (the `admin` realm role in Keycloak, or the Cognito group `admin`); everyone else gets 403.

| Method | Path | Body |
|---|---|---|
| `GET`, `POST` | `admin/plans` | `{ "key", "name", "price": { "amount_cents", "currency", "interval": "month" \| "year" }, "is_default", "entitlements": { "<key>": <value> } }` |
| `GET`, `PUT`, `DELETE` | `admin/plans/{plan_id}` | `PUT` replaces the plan; add `updated_at` to refuse an outdated edit. The default plan, plans users are on, and plans linked to a payment product cannot be deleted (409) |
| `POST` | `admin/plans/{plan_id}/preview` | `{ "entitlements": { "<key>": <value> } }`. Returns what replacing the plan's values would do, and stores nothing |
| `GET`, `PUT` | `admin/users/{user_id}/plan` | `{ "plan_id" }` |
| `PUT`, `DELETE` | `admin/users/{user_id}/grants/{key}` | `{ "value": <value> }` |

Making a plan the default unsets the previous default. Unknown keys and values of the wrong kind are rejected with 400 and named. A key left out of `entitlements` is off, or 0.

Reading plans also returns `users`, how many are on each plan, and `linked_to_payment`, whether billing sells it. The links come from the billing configuration and are read when the API starts, so a new plan that the configuration already names can be bought only after a restart.

When editing a plan:

- **Its key is fixed.** `PUT` needs the current `key` and answers 400 to another one.
- **Outdated edits are refused.** Send the `updated_at` you read. If the plan has changed since, the answer is 409 and nothing is stored. Without `updated_at`, the last edit wins.
- **Users are re-checked only if a value changes.** What no longer fits is then suspended, and what fits again is restored. A new name, price or default suspends nothing.

The preview counts what that re-check would do, with each user's grants taken into account:

```json
{
  "users": 120,
  "affected_users": 14,
  "suspends": { "routes": 210, "domains": 3, "workspaces": 0, "members": 2, "conversions": 0 },
  "restores": { "routes": 0, "domains": 0, "workspaces": 0, "members": 0, "conversions": 0 },
  "routes_stopping": 230,
  "routes_starting": 0,
  "losing": { "conversions": 0, "mcp": 9, "api": 0 },
  "gaining": { "conversions": 0, "mcp": 0, "api": 0 }
}
```

`routes_stopping` counts routes that redirect now and would not, including those on a suspended domain. Users over a lower `monthly_clicks` are not counted. A preview that takes longer than 10 seconds is stopped with 503.

Every change made under `admin/` (plans, a user's plan, grants, and the blocks below) is recorded in the [audit log](#audit-log) in the same transaction: if the entry cannot be stored, the change is not applied.

## Administration

The [admin panel](../operate/admin-panel.md) uses these endpoints. They are for system administrators (the `admin` realm role in Keycloak, or the Cognito group `admin`); everyone else gets 403, including the Owner or Admin of a workspace.

### Overview, users and routes

| Method | Path | Returns |
|---|---|---|
| `GET` | `admin/overview` | Users in total, per plan (`users_by_plan`) and blocked; workspaces; domains; main routes in total and by status; `waiting_for_review`, the safety blocks in the [review queue](#reviewing-safety-blocks). Up to 30 seconds old |
| `GET` | `admin/users` | Users, newest first, with plan, grants (`[{ "key", "value" }]`), block, owned workspaces and route count. Query: `q` (part of the email or name), `plan_id`, `blocked` (`true` or `false`) |
| `GET` | `admin/users/{user_id}` | One user with the workspaces they own. Their plan, grants and effective entitlements are at `admin/users/{user_id}/plan` |
| `GET` | `admin/routes` | Main routes of every workspace, newest first, with status, `safety_blocked`, threat type, `plan_suspended`, admin block, workspace and Owner. Query: `status`, `threat` (such as `MALWARE`), `owner_id`, `domain` (domain name or id), `workspace_id`, `allowed` (`true` for routes an administrator allowed although they are flagged, `false` for the others), `q` (part of the short URL or destination; a pasted short URL matches without its scheme, query and fragment) |
| `GET` | `admin/routes/{route_id}` | One main route, the same fields |
| `GET` | `admin/domains` | Every domain, newest first, with `dns_status` and `dns_reason`, `last_check_at`, `next_check_at`, `plan_suspended`, owner and number of main routes. Query: `status` (`verified`, `failed`, `pending` or `shared`), `suspended` (`true` or `false`), `owner_id`, `q` (part of the name or the owner's email) |
| `GET` | `admin/domains/{domain_id}` | One domain, the same fields plus `certificate` and `records`: see [Domains](#domains-for-administrators) |
| `GET` | `admin/workspaces` | Every workspace, newest first, with type, Owner, `members`, `routes` and `plan_suspended`. Query: `suspended`, `owner_id`, `q` (part of the name or the Owner's email) |
| `GET` | `admin/workspaces/{workspace_id}` | One workspace, the same fields |
| `GET` | `admin/workspaces/{workspace_id}/members` | Members, longest-standing first, with role, `joined_at` and `plan_suspended` |
| `GET` | `admin/workspaces/{workspace_id}/invitations` | Invitations that can still be accepted, newest first, with role, sender and `expires_at`. Never with their token |

A route's `status` is how visitors are served, in this order:

1. `admin`: a system administrator blocked the route, or its workspace's Owner.
2. `plan`: suspended by its Owner's plan, or on a suspended domain.
3. `safety`: blocked by a safety check; `threat` names the threat type.
4. `active`: it redirects.

A route with several blocks is counted and listed once, under the first that applies. `safety_blocked`, `plan_suspended`, `admin_blocked_at` and `owner_blocked` say which of them stand. Variants are not counted as routes.

Lists return `{ "items": [...], "next_cursor" }`. Pass `next_cursor` back as `cursor` for the next page; it is absent on the last page. `limit` is 1 to 200, 50 by default.

### Domains for administrators

- **`dns_status`** is the result of the last DNS check. A `failed` domain may still redirect: the router doesn't look at this status. `shared` domains are trusted by configuration and not checked, so they have no `dns_reason`, check times or owner.
- **`dns_reason`** is `not_checked`, `txt_record_missing`, `txt_record_mismatch`, `a_record_missing`, `a_record_invalid`, `aaaa_record_invalid`, `dns_timeout`, `dns_error: <message>`, or for a passed check `txt_record_valid` or `a_record_valid`.
- **`next_check_at`** is absent until the first check after this field was introduced. A time that is long past means that checks have stopped.
- **`certificate`** is `{ "state", "expires_at" }`, read from the router's API: `valid`, `expired`, `none`, or `unknown` when it doesn't answer within 2 seconds.
- **`records`** are the DNS records the domain needs: `{ "txt_name", "txt_value", "target_name", "ipv4", "ipv6" }`. `target_name`, for a CNAME record, is absent if none is set. `records` is absent for a shared domain, and when the verification service doesn't answer within 2 seconds.

### Blocking routes and users

| Method | Path | Does |
|---|---|---|
| `POST` | `admin/routes/{route_id}/block` | Stops the route and its variants redirecting within a minute. A passing safety check or a plan restore does not lift it. Ends an approval of flagged addresses |
| `POST` | `admin/routes/{route_id}/unblock` | Lifts an administrator's block and any safety block. A plan suspension stays. With a safety block, `findings` is required too: see [Reviewing safety blocks](#reviewing-safety-blocks) |
| `POST` | `admin/users/{user_id}/block` | Serves every route in every workspace the user owns as blocked, whoever created it, and refuses the user's API and MCP requests. Refused (403) for a system administrator and for yourself |
| `POST` | `admin/users/{user_id}/unblock` | Restores the user's access. Their routes are served by their own status again; those blocked by an administrator, a safety check or the plan stay blocked |

Each takes `{ "reason": "..." }`, 1 to 500 characters, and returns 204. The reason is shown only to administrators: the route's owner sees that an administrator blocked it, and visitors see the blocked page.

A blocked user can still sign in. Every request they make gets 403 with code `ACCOUNT_SUSPENDED`, except `GET user/me`, which returns `"is_blocked": true` so the dashboard can tell them to contact support. A block takes effect within 30 seconds on every API instance.

### Accepting the Terms

When the API is configured with a [version of the Terms](../operate/deployment.md#terms-and-policies), every request of a user who has not accepted that version gets 403 with code `TERMS_NOT_ACCEPTED`, and so does every MCP call. The message has the dashboard's address, where users accept. Redirects are not affected.

These still work:

| Method | Path | Does |
|---|---|---|
| `GET` | `user/me` | Returns `"terms": { "version", "required", "previously_accepted" }`. Without a configured version, `terms` is absent |
| `POST` | `user/terms-acceptance` | Takes `{ "version": "2027-01-15" }` and returns 204. Accepting twice keeps the first time. 409 if it isn't the current version |
| any | `admin`, `admin/...` | The administration |

The table `terms_acceptances` keeps who accepted which version and when. A blocked user gets `ACCOUNT_SUSPENDED`, also when they try to accept.

### Reviewing safety blocks

A route blocked by a safety check waits in a queue until an administrator decides on it.

| Method | Path | Does |
|---|---|---|
| `GET` | `admin/reviews` | Main routes whose safety block waits for a decision, longest first, with the fields of `admin/routes`. Routes blocked by an administrator, or whose Owner is blocked, are left out while that block stands. Query: `cursor`, `limit` |
| `POST` | `admin/routes/{route_id}/keep-blocked` | The route stays blocked and leaves the queue. It returns when a check finds a threat not in `findings`, or no threat any more |
| `POST` | `admin/routes/{route_id}/unblock` | Allows the route. Later checks that find only the threats in `findings` do not block it again; any other threat does. The approval is for this route alone |

Both take `{ "reason": "...", "findings": [{ "url", "threat" }] }` and return 204. `findings` is what the administrator was shown: the route's `safety.findings`, or `[]` when `safety.cleared_at` is set. If it is not what is flagged now, or the safety block is gone, the answer is 409 and nothing changes. Allowing with `[]` lifts the block and approves nothing.

A route with a safety block or an approval has `safety`: `findings` (each flagged address with its threat type; empty for a block from before they were recorded), `flagged_since`, `last_checked_at`, `cleared_at` (since when checks find nothing any more; `findings` is then what was flagged before), `waiting_since`, and the decision: `decision` (`kept` or `allowed`), `decided_findings`, `decided_by`, `decided_by_email`, `decided_at` and `decision_reason`. A passed check never unblocks a route by itself.

### Audit log

`GET admin/audit` lists administrators' changes, newest first. Query: `actor_id` (the administrator), `action`, `target_type` (`plan`, `user` or `route`), `target_id`, and `from` and `to` (RFC 3339 times; `from` included, `to` excluded). Paged like the lists above.

Each entry holds `at`, `actor_id`, `actor_email`, `action`, `target_type`, `target_id`, `target_label`, `before`, `after` and `reason`. `target_label` is the target's current name: a user's email, a route's short URL or a plan's name. It is absent when the target was deleted, except for plans, which keep their recorded name. Actions are `plan.create`, `plan.update`, `plan.delete`, `user.plan.set`, `user.grant.set`, `user.grant.delete`, `user.block`, `user.unblock`, `route.block`, `route.unblock` and `route.keep_blocked`. Entries are never changed or deleted by the API.

## Conversions

Members can read a workspace's conversions. Owners and Admins can change them. People outside the workspace get 404.

Create a draft. The response is the only time `secret_key` is shown:

```bash
curl -X POST "$API/api/v1/workspaces/$WORKSPACE/conversions" \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' -d '{
    "name": "Purchase",
    "currency": "EUR",
    "window_days": 30,
    "counting": "OncePerClick",
    "allowed_origins": ["https://shop.example"],
    "steps": [
      { "key": "cart", "name": "Added to cart" },
      { "key": "purchase", "name": "Purchase", "default_value": "5.00" }
    ]
  }'
```

- The last step is the conversion. A step's `key` cannot be renamed. Removing a step after the first activation archives it.
- `counting` is `OncePerClick` or `Every`.
- `route_ids` limits the conversion to those routes. Leave it out to cover the whole workspace.
- Values are decimal strings with up to 4 decimals.

Replace the definition. Send the `version` you read; if someone else saved first, the response is 409:

```bash
curl -X PUT "$API/api/v1/workspaces/$WORKSPACE/conversions/$CONVERSION" \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' -d '{
    "version": 1,
    "name": "Purchase",
    "currency": "EUR",
    "window_days": 30,
    "counting": "Every",
    "steps": [{ "key": "purchase", "name": "Purchase" }]
  }'
```

Rotate the secret key:

```bash
curl -X POST "$API/api/v1/workspaces/$WORKSPACE/conversions/$CONVERSION/rotate-secret" \
  -H "Authorization: Bearer $TOKEN"
```

`POST .../activate`, `.../pause` and `.../archive` change the status. Archiving is final. Activating needs a verified short domain with a valid certificate that is shared or belongs to the workspace owner. Otherwise the response is 422 and `details` is `domain_missing`, `domain_not_owned`, `domain_unverified` or `certificate_missing`.

Invalid definitions return 400, and `details` lists the fields.

Members can read a conversion's recent events, newest first:

```bash
curl "$API/api/v1/workspaces/$WORKSPACE/conversions/$CONVERSION/events?limit=50&offset=0" \
  -H "Authorization: Bearer $TOKEN"
```

- Events are `pending` while their click is awaited (up to 15 minutes), then `attributed`, `unattributed` or `rejected`. Refunds are `refunded`, `invalid` or `rejected`. `reason` says why.
- `applied` is the part of a refund that reduces revenue.
- Repeated events are shown once. Rejected events are kept for 30 days.

`GET workspaces/{workspace_id}/conversions/domains` lists the domains Owners and Admins can choose, and for Members those in use. `GET domains/{id}/conversions` lists the running conversions that removing a domain of yours would stop.

### Conversion statistics

Members can read a conversion's statistics:

```bash
curl "$API/api/v1/workspaces/$WORKSPACE/conversions/$CONVERSION/stats/summary?from=2026-03-01&to=2026-03-30" \
  -H "Authorization: Bearer $TOKEN"
```

The last path segment is one of:

| Statistics | Returns |
|---|---|
| `summary` | Key figures for the period and the one of equal length before it, and `incomplete_from` |
| `timeseries` | One entry per day, with days without data as zero |
| `funnel` | Trackable clicks, then each step: clicks, observed clicks, completion, median time from the previous stage |
| `time-to-convert` | Converting clicks in `<1h`, `1-24h`, `1-3d`, `3-7d` and `7d+` |
| `routes`, `geographic`, `devices`, `browsers`, `sources` | One row per route, country, device, browser or source (`browser` or `server`) |

Query parameters:

- `from` and `to` are UTC days, both included. The default is the last 30 days, and the longest period is 366 days.
- `route_id`, `country`, `device` and `browser` filter every figure: clicks and conversions alike. Unattributed events cannot be filtered, so they are left out and `unattributed` is `null`.

How the figures are defined:

- **Trackable clicks** are clicks on the conversion's routes whose destination received a click ID. They are the denominator of every rate. When the conversion's routes change, the current routes apply to the whole period.
- **Conversions** are final-step events, counted on the day the event occurred. They include unattributed events unless a filter is set. Test and rejected events never count.
- **Conversion rate** is distinct converting clicks divided by trackable clicks, both counted on the day of the click. A Monday click that converts on Friday raises Monday's rate. Without trackable clicks the rate is `null`, not zero.
- **Net revenue** is the sum of final-step values less valid refunds, per currency. It is never added across currencies. A refund counts on the date of the conversion it refunds: refunding part of a March purchase in April lowers March and leaves April unchanged. A refund of an unattributed conversion lowers the total but no route.
- **Average value** is net revenue divided by conversions in that currency.
- **Revenue per click** is the attributed net revenue of the period's clicks divided by trackable clicks.
- **Incomplete dates.** Clicks can convert until the attribution window ends, and an event can become attributed up to 72 hours after it is received. Click dates on or after `incomplete_from` can still rise, and each such day has `incomplete: true`. `incomplete_from` is today less the time within which 90% of this conversion's clicks convert, measured over the last 90 days. That time is never less than 72 hours or more than the window. With fewer than 50 conversions in those 90 days, the window is used.
- **Funnel.** A click counts at a step when it fired that step or any later one. `observed` counts clicks that fired the step themselves; the difference is inferred. `completion` is the share of the previous stage. `median_ms` is the median time from the previous stage, using each click's first event at each step, over clicks observed at both stages (`timed_clicks`). It is `null` below 5 such clicks.
- **Breakdowns** count attributed events by the day of the click, with net revenue per currency. Sources have no click count.

Two summaries span conversions:

```bash
# Every conversion except drafts: totals, revenue per currency, and each conversion's summary
curl "$API/api/v1/workspaces/$WORKSPACE/conversions/stats/summary?from=2026-03-01&to=2026-03-30" \
  -H "Authorization: Bearer $TOKEN"

# Each conversion covering a route, counting only that route's clicks
curl "$API/api/v1/workspaces/$WORKSPACE/conversions/routes/$ROUTE/summary" \
  -H "Authorization: Bearer $TOKEN"
```

Receiving events from sites and servers is described in [Conversion tracking](../../ui/docs/src/content/docs/conversion-tracking.md).

AI assistants such as Claude and Cursor can use Shortas through its remote MCP server at `/mcp`; see [Use Shortas from AI assistants](../../ui/docs/src/content/docs/ai-assistants.md).

## Public API

Customers' programs use a small API of its own at `/public/v1`, with keys instead of access tokens. The guide describes its requests: [Getting started](../../ui/docs/src/content/docs/api/index.md). Swagger doesn't show it.

### Keys

A key looks like `shortas_<id>_<secret>` and is sent as `Authorization: Bearer`. It acts as the person who created it, in one workspace. We store its ID and a hash of its secret, never the key.

- Keys don't work under `/api/v1` or at `/mcp`, and access tokens don't work under `/public/v1`.
- Every request checks the key, whether its creator is blocked, the Terms, their membership and the Owner's `api` entitlement, in this order. The usual checks of roles and limits follow.
- After a rotation the old secret works for 24 hours, unless the creator stops it at once.
- Removing someone from a workspace deletes their keys there.
- A person's keys share one allowance, of the same size as the dashboard's but separate from it.
- Web pages of any site can send requests and read the answers (CORS). The guide's examples run this way. Cookies are never accepted, only a key.

### What counts as a breaking change

Programs depend on the format, so it has its own types in `api/src/presentation/public_api`. Parameters and fields are named in snake_case, as everywhere in the API. Adding a request, an optional field of a request or a field of an answer is fine. Removing or renaming one, changing its meaning or type, or making a field required breaks programs and needs `/public/v2`.

### Add a request

1. Write the handler, and take the workspace from `KeyContext`. Load anything by ID through the functions there, which answer 404 outside the key's workspace.
2. Add it to `requests()` in `public_api/mod.rs`, with its query parameters. Others are refused.
3. Describe it in the guide's API section, with the method and path as code in a heading.
4. Add its case to the test that uses a key with another workspace's IDs.

Tests fail and name the request if you forget step 3 or 4.

## Internal APIs

Click Router API (routes and certificates in MongoDB) and Click Aggregator API (ClickHouse queries) are internal. They have no authentication and are reached only through the Management API. Each serves its own Swagger UI at `/swagger-ui` on the private network.
