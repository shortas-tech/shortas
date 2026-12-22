# Proposal

## Why

When Safe Browsing flags a link by mistake, an administrator can't fix it for good: they unblock the route, and the next hourly check blocks it again. Nothing tells administrators that a block needs a look either, or that a blocked destination has since become safe, and the panel can't say which address was flagged.

## What Changes

- **Review queue**: a new page in the admin panel lists safety blocks no administrator has decided on yet, oldest first and paged. The overview shows how many are waiting.
- **Evidence**: each block shows every flagged address with its threat type, since when it is flagged, and when it was last checked.
- **Two decisions**, each with a reason and an audit entry:
  - *Keep blocked* takes the route off the queue. It returns if the destination becomes safe or a new threat is found.
  - *Allow* unblocks the route and approves the flagged addresses for that route, so later checks that find only the same threats don't block it.
- **BREAKING** (behavior): unblocking a route with a safety block is now the same as Allow. Until now, unblocking never exempted a route from later checks.
- **Allowed routes** can be listed with a filter, and an administrator's block ends an approval.
- **Verifier**: reports every flagged address instead of only the first, and also reports checks that found nothing.
- Out of scope:
  - Reports from visitors.
  - Emails to owners or administrators.
  - Decisions on several routes at once.
  - Approvals that expire.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `admin-panel`: the review queue, the evidence and the decisions; the waiting count on the overview; a filter for allowed routes; Allow in place of Unblock for safety blocks.
- `admin-audit`: the new decisions are recorded with the addresses and threats they cover.
- `route-safety`: approved threats don't block a route; every flagged address and every passed check is reported.
- `route-blocking`: unblocking a safety block now exempts the approved addresses from later checks, which the spec rules out today.

## Impact

- **Route verifier** (`workers/route-verifier`): looks up all destinations of a route, a longer status message, and a message for passed checks too. More messages: one per completed check, up to 100 every 5 minutes by default.
- **API** (`api/`): one migration, how safety results are applied, the admin repository and controller, `docs/api/index.md`.
- **Admin panel** (`ui/admin`): one new page, plus the overview, routes list, route page and audit log.
- **Deployment**: API before verifier. Either order is safe; see design.md.
- **Customer dashboard, router, notification worker**: no change.
