# Design

## Context

See proposal.md for motivation. What shapes the approach:

- `PUT admin/plans/{id}` replaces the whole plan. `write_plan` reads the "before" values for the audit log outside its transaction and doesn't compare versions, so the last save wins.
- Every save queues one `ReconcileEntitlements` message per user on the plan, even if only the name changed. The outbox handles up to 100 messages every 5 seconds, oldest first, and administrators' blocks go through the same queue.
- `apply_suspensions` works out what to suspend for one owner: it ranks their resources by `plan_order` and compares the rank with the limit. Grants replace the plan's value per key.
- A suspended domain's routes stop redirecting too, although the routes themselves aren't marked as suspended.
- Polar products are linked to plan **keys** in the deploy configuration. `BillingService` keeps the links whose plan existed when the API started, and `sync_user` fails if a linked plan is missing.
- `GET admin/users/{id}/plan` already returns `usage` and `clickUsage`; the panel ignores them.
- `PlanDto` rejects unknown fields.

## Goals / Non-Goals

**Goals:**
- What the impact preview says is what the save then does.
- Safety rules hold in the API, not only in the panel.

**Non-Goals:**
- Changing how suspensions work or how fast they are applied.
- Reserving the previewed state: users keep creating resources while an administrator reads the preview.

## Decisions

### 1. A key is fixed after creation
`PUT` still takes `key`, so existing callers that send the plan back keep working, but answers 400 if it differs from the stored one. The panel shows the key as text.

*Alternative considered:* allow renaming plans that aren't linked. Rejected because the configuration may name a plan before billing is switched on, and a key has no use beyond identifying the plan.

### 2. Outdated edits are refused by `updatedAt`
`PUT` accepts an optional `updatedAt`, the value the caller read. If it isn't the stored one, the answer is 409 and nothing changes. The comparison happens with the plan row locked, and the audit log's "before" is read under the same lock. The panel always sends it and passes the string on unchanged, so no precision is lost.

It is optional so that existing scripts keep working. Making another plan the default already updates `updated_at` on the old one, so an open edit of that plan is refused too, which is right.

*Alternative considered:* a version column. It needs a migration and says nothing `updated_at` doesn't.

### 3. Impact preview
`POST admin/plans/{id}/preview` takes `{ "entitlements": {...} }`, validated like a save, and stores nothing:

```json
{
  "users": 120,
  "affectedUsers": 14,
  "suspends": { "routes": 210, "domains": 3, "workspaces": 0, "members": 2, "conversions": 0 },
  "restores": { "routes": 0, "domains": 0, "workspaces": 0, "members": 0, "conversions": 0 },
  "routesStopping": 230,
  "routesStarting": 0,
  "losing": { "conversions": 0, "mcp": 9 },
  "gaining": { "conversions": 0, "mcp": 0 }
}
```

- `users` are all users on the plan. `affectedUsers` are those for whom something is suspended or restored, or a feature goes on or off.
- `suspends` and `restores` count what the re-check would change.
- `routesStopping` counts routes that redirect now and wouldn't after, including those on a suspended domain. Routes already stopped by an administrator, a blocked Owner or a safety check are left out. `routesStarting` is the reverse.
- A user whose grant covers a key isn't affected by that key.

The API loads the plan's users and grants, resolves each user's values with the same code a request uses, and passes user ids and limits to the queries as arrays. The ranking SQL is shared with `apply_suspensions`, which is the same calculation for one owner. A test compares a preview with what the re-check then does.

The preview runs in a read-only transaction with a 10-second limit, so it can't hold up the database. Measured on a local PostgreSQL 15 with 10,000 users and 500,000 routes on one plan, an edit that affects every user takes 4.3 seconds.

*Alternative considered:* apply the edit in a transaction and roll it back. Exact, but it would lock every owner on the plan.

### 4. Re-check only when values change
`write_plan` queues the re-check only if a stored value differs from the new one. Changing the name or price, or making a plan the default, queues nothing. A key missing from the plan counts as its most restrictive value.

### 5. Plans in the admin API
`GET admin/plans` and `GET admin/plans/{id}` add `users` (how many are on the plan) and `linkedToPayment`. The latter is true when `BillingService` has a product for the key, and false when billing is off. `DELETE` answers 409 for a linked plan, in addition to the two existing refusals.

A plan created with a key the configuration already names can be sold only after the API restarts, because links are read at startup. This is documented, not changed.

### 6. Panel
"Plans" goes into the navigation after Users.

- `/plans`: name, key, price, users (linking to `/users?plan=`), and marks for the default and for payment links.
- `/plans/new` and `/plans/{id}`: the same form with name, price and one control per entitlement, on or off for flags, a number or "Unlimited" for limits. The plan page adds Make default, Delete and the plan's history.
- **Saving**: the confirmation lists the values before and after, as the user page does. If any value changed it loads the preview first, and confirming is possible only once the preview is shown. If it fails, the dialog offers to try again. Lowering `monthly_clicks` adds a note that the effect on analytics isn't counted.
- **409**: the dialog closes, the current plan is loaded, and a message says that nothing was saved. What the administrator typed is lost, so nobody saves old values over new ones by accident.
- **Delete** isn't offered while users are on the plan, or it is the default or linked to a payment product; the page says which applies.
- **User page**: the entitlements table gets a "Used" column. `workspace_members` is counted per workspace, so it shows none. Clicks show as unknown when the count can't be read.
- Audit entries about a plan that still exists link to its page.

## Risks / Trade-offs

- [An edit to a plan with very many users takes long and delays administrators' blocks, which share the queue: 6,000 users take about 5 minutes, before the routes themselves are re-sent] → The preview shows the number of users first, and edits that change no value queue nothing. This limit exists today; giving blocks priority in the queue would be a separate change.
- [The preview is too slow on a very large plan, so its limits can't be edited in the panel] → The API still accepts the edit. The time limit protects everyone else.
- [Numbers differ slightly after saving because users kept working] → The dialog says the numbers are as of now.
- [An administrator thinks changing the price changes what customers pay] → The form says that it doesn't, next to the price, and says what to update.

## Migration Plan

1. Deploy the API. The current panel keeps working: `admin/plans` only gains fields.
2. Deploy the admin panel.

**Rollback:** panel first, then API. The previous API rejects `updatedAt`, so the new panel couldn't save plans with it.
