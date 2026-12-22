# Tasks

## 1. Route verifier

- [x] 1.1 Make `check_urls` look up every web destination and return all `{url, threat}` pairs, with the address as registered (design 4); verify with `wiremock` tests for two unsafe destinations, one address with two threat types, an address `gglsbl-rest` returns in another form, and an unsafe one next to a failed lookup
- [x] 1.2 Add `findings` to `RouteStatusChangedMessage`, keeping the existing fields; verify with a test of the JSON for one and two findings
- [x] 1.3 Publish a `Safe` result for every completed check without a threat, from the worker and from `POST /v1/routes/{id}/verify`; verify with tests that a passed check publishes once and an incomplete one publishes nothing
- [x] 1.4 Describe the message in `workers/route-verifier/README.md`; verify that the example matches the JSON in the test from 1.2

## 2. API: storing results

- [x] 2.1 Add the migration for `route_safety` with its index and the rows for existing safety blocks (design 2); verify on a database with active, safety-blocked, admin-blocked and variant routes that only main routes with a safety block get a row
- [x] 2.2 Add the domain type for findings with the "covered" rule and the filter on current destinations; verify with unit tests for the same, fewer, more and different findings and another threat type
- [x] 2.3 Add the repository method that applies a result in one transaction (design 3); verify with repository tests for every row of the table in design 3, for a repeated result keeping `waiting_since`, and for the workspace counts
- [x] 2.4 Use it in the RabbitMQ consumer in place of `apply_safety_status`, read `findings` with the fallback to the older fields, and treat a missing route as done; verify with tests for new, older and `Safe` messages, a late result and a deleted route
- [x] 2.5 Verify with a repository test that an owner's edit saved after a decision leaves the decision and the evidence as they were

## 3. API: decisions

- [x] 3.1 Add `keep_blocked` to the admin repository, with its audit entry in the same transaction; verify with repository tests that the route stays blocked and leaves the queue, and that nothing is stored when the entry can't be
- [x] 3.2 Make `unblock_route` record the approval, and `block_route` end one (design 6); verify with repository tests that the same threat doesn't block the route again, that a new one does, that another route to the same address is still blocked, and that a block followed by an unblock leaves no approval
- [x] 3.3 Refuse a decision with 409 when the findings differ or the safety block is gone; verify with repository tests for a new finding and for a second administrator
- [x] 3.4 Add the queue query, `waitingForReview` in the overview, `safety` in `AdminRoute` and the `allowed` filter; verify with repository tests for order, paging, blocked Owners, admin-blocked and plan-suspended routes
- [x] 3.5 Add the endpoints of design 5 and update `docs/api/index.md`; verify with controller tests for each, including forbidden for non-administrators, a missing reason and the OpenAPI document

## 4. Admin panel

- [x] 4.1 Add the Review page and its navigation entry, with paging, evidence, an empty state and cards on a phone; verify with page tests, including that flagged addresses aren't links
- [x] 4.2 Add the Allow and Keep blocked confirmations, listing what they cover, and reload with a message on 409; verify with page tests for each, a missing reason, a conflict and a block without findings
- [x] 4.3 Show evidence and decision on the route page, and call Unblock Allow when there is a safety block; verify with page tests for a safety block, an administrator's block, both, and an allowed route
- [x] 4.4 Add the waiting count to the overview and the "allowed" filter to the routes list; verify with page tests
- [x] 4.5 Describe both decisions in words in the audit log; verify with unit tests of the wording, including older unblock entries

## 5. Integration checks

- [x] 5.1 On the local stack, create a route to a Google test URL and let a check block it; verify that it appears in the queue with its address, and that once allowed it redirects and still does after the next check
- [x] 5.2 Give the allowed route a condition to a second test URL; verify that the next check blocks it and both addresses are shown
- [x] 5.3 Keep a route blocked, then change its destination to a safe address; verify that it stays blocked and returns to the queue as no longer flagged
- [x] 5.4 Review the new page and dialogs at 1440, 1024 and 390 px; verify that nothing overflows or needs sideways scrolling on a phone
- [x] 5.5 Run the API, verifier and panel tests, the type check, the panel build and `openspec validate admin-moderation-queue --strict`; verify that all pass

## Workflow follow-up

- Archive `route-safety-checks` before this change: both change the `route-safety` spec.
- Deploy in the order given in design.md: API, then route verifier, then admin panel.
