# Design

## Context

See proposal.md for motivation. What shapes the approach:

- The verifier re-checks a route it blocked every hour and publishes `Blocked` each time it is still flagged. `RouteService::apply_safety_status` applies it without looking at earlier decisions, which is why an unblock doesn't last.
- `check_urls` stops at the first unsafe destination, and the message carries one `threat_url` and `threat_type`. The API reads only `route_id`, `new_status` and `blocked_reason`.
- When a blocked route passes, the verifier only logs it. When an owner edits a blocked route, it is registered again and the verifier's own status goes back to `Active`, so the verifier can't tell that the API still has it blocked.
- `apply_safety_status` reads the whole route, then writes it back, in separate steps. For a deleted route it returns an error, so the message is put back in the queue again and again.
- `EffectiveStatus` and the SQL behind the admin lists (`ADMIN_ROUTES`) already combine the admin, plan and safety blocks.
- The API is the only reader of the `route.status.changed` exchange.

## Goals / Non-Goals

**Goals:**
- The API is the only place that knows about decisions.
- Applying a result and recording a decision are each atomic, and safe to repeat.

**Non-Goals:**
- Keeping every past check. Only the current evidence is stored; decisions are in the audit log.
- Changing how often routes are checked.

## Decisions

### 1. The API decides, the verifier reports
The verifier keeps sending what it finds, and the API compares it with the approval. The verifier doesn't learn about approvals, and checks an allowed but flagged route every hour as it does today.

*Alternative considered:* tell the verifier to skip approved addresses. Rejected because approvals would live in two stores, and the verifier would have to be reachable for a decision to work.

### 2. A table of its own
Add `route_safety`, one row per main route that was ever flagged, deleted with its route:

| Column | Meaning |
|---|---|
| `route_id` | primary key |
| `findings` | JSON array of `{url, threat}`, sorted, from the last check that found something |
| `flagged_since` | first check of the current run of flagged checks |
| `last_checked_at` | last completed check |
| `cleared_at` | set when a check finds nothing, emptied when a check finds something |
| `waiting_since` | set while the route waits for a decision; the queue's order |
| `decision` | `kept`, `allowed` or empty |
| `decided_findings` | the findings the decision covers |
| `decided_by`, `decided_at`, `decision_reason` | who, when and why |

A partial index on `(waiting_since, route_id)` where it isn't null serves the queue. The migration adds a row, waiting since the route's `updated_at`, for every main route whose status is `Blocked`.

*Alternative considered:* columns on `routes`. Rejected because `RouteRepository::update` writes the whole row from what the caller read earlier, so it could overwrite a decision.

### 3. How a result is applied
A new repository method takes the result, locks the route row, and does everything in one transaction, including the workspace counts and the message that syncs the router:

| Result | Route now | Effect |
|---|---|---|
| threats, all covered by `allowed` | any | update evidence only |
| threats, all covered by `kept` | blocked | update evidence only |
| any other threats | any | block, empty the decision, wait for review |
| no threats | blocked | set `cleared_at`; wait for review if it was just set |
| no threats | active | update the row if there is one |

"Covered" means every `{url, threat}` found is in `decided_findings`. A route that already waits keeps its `waiting_since`, so hourly checks don't move it to the back.

Findings whose address isn't among the route's `web_destinations()` are dropped first. If none are left, the result is ignored: the destination changed, and a new check is already due. The verifier must therefore report each address exactly as it was registered, not as `gglsbl-rest` returns it.

The router is updated through the outbox, as administrators' blocks are, instead of by a direct call whose failure is only logged. A missing route counts as done.

*Alternative considered:* keep `apply_safety_status` and add a check before it. Rejected because a decision could land between the check and the write.

### 4. The message
Add `findings: [{url, threat}]` to `RouteStatusChangedMessage` and keep the existing fields. For a check that found nothing, `new_status` is `Safe` and `findings` is empty. It is sent for every completed check, because the verifier can't tell which routes the API has blocked (see Context). The API ignores it with one lookup when the route has neither a safety block nor a `route_safety` row.

Without `findings`, from an older verifier, the API uses `threat_url` and `threat_type`. An older API ignores any status but `Blocked`. So the two can be deployed in either order.

`check_urls` looks up all destinations before answering. Unsafe still wins over a failed lookup, as required today; such a result can miss a threat, which the next check adds.

### 5. Endpoints
- `GET /admin/reviews`: the queue, with a cursor on `(waiting_since, route_id)`.
- `POST /admin/routes/{id}/keep-blocked`: `{reason, findings}`.
- `POST /admin/routes/{id}/unblock`: gains `findings`, required when the route has a safety block.
- `GET /admin/routes`: gains `allowed=true`. A route with an approval and no safety block is "allowed".
- `AdminRoute` gains `safety`: the evidence and the decision. The overview gains `waitingForReview`.

`findings` is what the administrator was shown. If it differs from the stored findings, or the route no longer has a safety block, the answer is 409 and the panel reloads. This is what makes a decision cover only what was reviewed.

*Alternative considered:* a version number. Rejected because hourly checks change the row without changing what was reviewed, which would cause needless conflicts.

### 6. One way to unblock
Unblock and Allow are the same endpoint and still lift an administrator's block too. The panel calls it Allow when there is a safety block. A block with no stored findings can be allowed, but approves nothing; the confirmation says so.

Blocking a route as an administrator empties an `allowed` decision. That is how an approval is withdrawn, and it needs no further action in the panel.

The queue leaves out routes that are blocked by an administrator or whose Owner is blocked, by reading the effective status, not by changing `waiting_since`. They return by themselves when that block is lifted.

### 7. Audit
Add the action `route.keep_blocked`. `route.unblock` stays, so old entries and filters keep working. Both record the findings and the decision in `before` and `after`. The panel words an unblock that approved findings as "Allowed".

### 8. Panel
"Review" is added to the navigation between Overview and Users. The page uses the existing `usePages`, `Pager`, `ReasonDialog` and `table-cards`. Each row offers Allow, Keep blocked and a link to the route; blocking the Owner is done on the Owner's page, which already shows how many routes it affects. Flagged addresses are plain text everywhere in the panel, so nobody opens one by accident.

## Risks / Trade-offs

- [An administrator allows a link that is really dangerous] → The confirmation names the address and threat, a reason is required, the audit log keeps it, and the "allowed" filter lists all such routes.
- [A page turns bad later at an approved address] → If the threat type is the same, the approval still covers it. Accepted for now; expiring approvals would be a separate change.
- [A threat list that flips back and forth] → A kept route returns to the queue each time it is cleared. Only a change adds it again, not every passed check.
- [More messages] → At most one per completed check, about 28,800 a day with default settings.
- [A lost message] → Flagged routes are reported again within the hour. A lost "safe" result is reported again at the next daily check.
- [Existing approvals of false positives] → There are none to carry over: earlier unblocks were undone by the next check if the address was still flagged.

## Migration Plan

1. Deploy the API. Its migration creates the table and puts existing safety blocks in the queue. The old verifier's results are understood.
2. Deploy the verifier. The evidence of existing blocks is filled in at their next check.
3. Deploy the admin panel.

**Rollback:** the previous API ignores the table and the `Safe` messages. Allowed routes that are still flagged get blocked again within the hour, as before this change.
