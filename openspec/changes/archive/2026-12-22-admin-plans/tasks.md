# Tasks

## 1. API: safe plan writes

- [x] 1.1 Refuse a changed key in `PUT admin/plans/{id}` (design 1); verify with repository and controller tests that a different key answers 400 and stores nothing, and that the same key saves
- [x] 1.2 Accept `updatedAt` and answer 409 when it is outdated, comparing and reading the audit "before" with the plan locked (design 2); verify with repository tests for an outdated, a current and a missing `updatedAt`, two concurrent saves, and an edit of the old default after another plan became the default
- [x] 1.3 Queue the re-check only when a value changes (design 4); verify with repository tests for a changed name, price and default, a changed value, and a missing key set to its most restrictive value
- [x] 1.4 Refuse to delete a plan linked to a payment product; verify with controller tests with billing on and off
- [x] 1.5 Describe these rules in the plan administration part of `docs/api/index.md`, and that a newly created plan named in the billing configuration can be sold only after an API restart; verify the described responses against the tests from 1.1 to 1.4

## 2. API: plan details and impact

- [x] 2.1 Add `users` and `linkedToPayment` to `GET admin/plans` and `GET admin/plans/{id}` (design 5); verify with repository and controller tests, and that the current panel tests still pass
- [x] 2.2 Share the ranking SQL between `apply_suspensions` and a calculation for many owners; verify that the existing suspension tests pass unchanged
- [x] 2.3 Add the impact calculation (design 3); verify with repository tests for each kind of resource, grants, unlimited values, swapped order, routes on suspended domains, routes stopped for another reason, restores, features going on and off, and a plan without users
- [x] 2.4 Verify with a repository test that a preview equals what saving and re-checking every user then changes, for a mixed set of users
- [x] 2.5 Add `POST admin/plans/{id}/preview` with its time limit and document it; verify with controller tests for non-administrators, an unknown plan, invalid values and the OpenAPI document, and with a repository test that nothing is stored

## 3. Admin panel

- [x] 3.1 Add the plans list with its navigation entry and cards on a phone; verify with page tests for counts, links and marks
- [x] 3.2 Add the form for creating a plan; verify with page tests for flags, limits, unlimited, price, invalid input and a key already used
- [x] 3.3 Add the plan page with editing and the confirmation with its impact; verify with page tests for a lowered limit, a changed name only, the click note, a failed preview and a conflict
- [x] 3.4 Add Make default and Delete with their confirmations; verify with page tests for each, and for every reason Delete isn't offered
- [x] 3.5 Show the plan's history on its page and link plan entries in the audit log to it; verify with page tests, including that a deleted plan has no link
- [x] 3.6 Show usage and suspended counts on the user page; verify with page tests for a user over a limit, unlimited values and an unknown click count
- [x] 3.7 Mention plan editing in `docs/deployment/admin-panel.md`; verify that the described steps match the panel

## 4. Integration checks

- [x] 4.1 On the local stack, create a test plan, move the test user to it, and lower `routes` below their usage; verify that the preview's numbers match the routes that stop redirecting, that raising the limit restores them, and that the user's plan is put back and the test plan deleted
- [x] 4.2 Measure the preview on a throwaway database with 10,000 users and 500,000 routes on one plan; verify that it finishes within its time limit and record the time in design.md
- [x] 4.3 Review the new pages and dialogs at 1440, 1024 and 390 px; verify that nothing overflows or needs sideways scrolling on a phone
- [x] 4.4 Run the API and panel tests, the type check, the panel build and `openspec validate admin-plans --strict`; verify that all pass

## Workflow follow-up

- Deploy the API before the admin panel.
- Continue with the read-only `admin-tenants` change.
