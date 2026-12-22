# Design

## Context

See proposal.md for why. What shapes the approach:

- Admin reads live in `admin_query.rs`. Its `ADMIN_ROUTES` CTE already has the domain name, the stored status and whether the Owner is blocked. Its effective status must stay in step with `served()`.
- `AdminRoute.threat` is the stored `status_reason`, which can be null, so it does not reliably say that a safety block exists.
- `POST /admin/routes/{id}/unblock` already lifts both blocks whatever else stops the route. Only the panel hides the action.
- Audit entries are insert-only and hold target IDs. Plan changes are recorded as `{ "planId": … }`.
- The Users, Routes and Audit pages each repeat the same "load more" code over keyset cursors, which only go forward. Owned workspaces and users by plan arrive whole.

## Goals / Non-Goals

**Goals:**
- Make additions to the API only, so the API and the panel can be deployed in either order without errors.
- Leave what blocks and unblocks do as it is.

**Non-Goals:**
- Reasons for plan and grant changes.
- Splitting the `admin` effective status, which is shared with `served()`.
- A visual redesign beyond the phone layout (design 10).

## Decisions

### 1. Match the short URL as one string in SQL
Besides `dest`, `q` is matched against `domain_name || '/' || ltrim(link, '/')`. For that comparison only, the search text has its scheme, query, fragment and trailing slash removed. `dest` is still compared with the text as typed, because destinations contain schemes and queries. The existing `link` match stays, for routes without a domain. Pattern characters are still escaped by `contains`.

*Alternative:* parse the text into a host and path and match both exactly. That is stricter, but partial input such as `acme.com/spr` would stop working.

### 2. `domain` accepts a name or an ID
The panel has no list of domains, and administrators know names, not IDs. `domain` on `GET /admin/routes` accepts either: a UUID is compared with the ID as today, anything else with the domain name, exactly and ignoring case. The panel offers a text field and keeps the value in the page URL.

*Alternative:* a domains endpoint and a picker. That belongs with the later domain pages.

### 3. Report the safety block explicitly
`AdminRoute` gains `safetyBlocked`, true when the stored status is not `Active`. The panel offers Unblock when `adminBlockedAt` or `safetyBlocked` is set, and builds the dialog's text from those plus `ownerBlocked` and a new `planSuspended`. Both values are already computed in the CTE.

`planSuspended` is needed because the effective status hides a plan suspension behind an administrator's block.

### 4. Tell Owner blocks apart in the panel only
With status `admin`, a route with `adminBlockedAt` reads "Blocked by administrator"; otherwise it reads "Owner blocked". The status filter and overview counts don't change, so they still agree with `served()`.

### 5. Grants in the users list
`AdminUser` gains `grants: [{ key, value }]`, read with one aggregate subquery per listed user and limited to known keys, as `map_grant` does. The table shows them as compact badges.

### 6. One confirmation dialog, with an optional reason
`ReasonDialog` is split: a base dialog handles the title, body, busy and error states, Escape and focus; the reason field is added for blocks. Plan and grant changes use the base with a list of changes. Focus stays inside the dialog and returns to the control that opened it.

The list compares effective values before and after, where a grant outweighs the plan. This is computed in the panel from the plan, plans and grants it already loads. The plan select stays bound to the stored plan, so cancelling needs no reset.

*Alternative:* a preview endpoint. It would guarantee agreement with the API's resolution, but the rule is a single fallback and the page already shows both inputs.

### 7. Name audit targets when reading
`GET /admin/audit` adds `targetLabel`, found by joining users, routes with domains, and plans on the entry's type and ID. It is null when the target is gone. A deleted plan's name comes from the entry's `before.name`. The panel links only users and routes that have a label.

Names are current, not as they were at the time. *Alternative:* store the label when writing. That needs a migration and leaves older entries without one.

The wording of changes is built in the panel, by action, with plan IDs resolved against the plans list. Unknown actions fall back to the changed fields, so a new action never shows an empty change.

### 8. Previous and Next on the existing cursors
One `Pager` control replaces "Load more". There are two sources of pages:

| Table | Pages from | Rows |
|---|---|---|
| Users, Routes, Audit | API cursor | 50 |
| History of a user or route | API cursor | 20 |
| Owned workspaces, Users by plan | rows already loaded | 10 |

Entitlements and Routes by status have fixed rows and are not paged.

A shared `usePages` hook serves the cursor tables and drops responses that belong to earlier filters. On the three list pages the current cursor is in the page URL, and the earlier cursors and row offset are in the browser history entry, so going back from a detail page restores the page. A cursor opened from a copied link has no earlier cursors: it offers "First page" instead of Previous, and shows no row range. History keeps its position in the component. Setting a filter removes the cursor.

The pager shows the range ("51–100"), not a total or page numbers. The history badge shows a number only when all entries fit on one page.

*Alternative:* numbered pages with totals. That needs offset queries and a count for every filter, which gets slower as routes grow, and rows shift between pages when new ones arrive.

### 9. Record a first grant without a value before
"No grant" and "unlimited" were both recorded as null in a grant's `before`. A first grant now leaves the key out. Older entries keep null, so for limits the panel says it may have been either. No entry is rewritten.

### 10. Cards on a phone
Up to 640 px, each row of the users, routes, audit and entitlements tables becomes a card, using CSS and a label on each cell, so there is one markup for both. Up to 860 px the brand and Sign out share one row above the navigation, and the signed-in name is hidden.

## Risks / Trade-offs

- [Search over a joined string cannot use a plain index] → The current `ILIKE '%…%'` cannot either. Add a trigram index if it proves slow.
- [Two rules for effective values, in the API and the panel] → A panel test covers a grant outweighing the plan, and the page reloads the API's values after each change.
- [The user block count is as old as the page] → Accepted: it shows scale, and the block applies to every route at the time it is made.
- [The layout review could grow into a redesign] → It fixes defects only (overflow, clipping, overlap, unreadable or unreachable controls). Anything else is listed for a decision.

## Migration Plan

No migration. Deploy the API, then the panel. Rolling back either is safe, because the additions are ignored by older code. If the panel goes first, new labels and grants are missing until the API follows, so it must tolerate absent fields.
