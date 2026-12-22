# Tasks

## 1. Admin read API

- [x] 1.1 Match `q` on `GET /admin/routes` against the whole short URL (design 1); verify with repository tests for a pasted URL with scheme, query and different case, a partial `domain/path`, a destination with a query, a route without a domain, and a literal `%` and `_`
- [x] 1.2 Accept a domain name or ID in `domain` on `GET /admin/routes`; verify with tests for an ID, a name in another case and an unknown name
- [x] 1.3 Add `safetyBlocked` and `planSuspended` to `AdminRoute`; verify with repository tests for a safety block without a reason, one under a plan suspension, and one whose Owner is blocked
- [x] 1.4 Add `grants` to `AdminUser`; verify with repository tests for a user with none, several and an unknown key
- [x] 1.5 Add `targetLabel` to the entries of `GET /admin/audit`; verify with repository tests for a user, a route with and without a domain, a plan, a deleted route and a deleted plan
- [x] 1.6 Update `docs/api/index.md` for 1.1 to 1.5; verify each new field and query rule is listed

## 2. Shared panel pieces

- [x] 2.1 Split `ReasonDialog` into a base confirmation dialog and the reason variant, keeping focus inside and returning it on close (design 6); verify the existing block tests pass and add tests for Tab, Escape and returned focus
- [x] 2.2 Add `usePages` and the `Pager` control (design 8); verify with tests for next, previous, the last page, a single page showing no controls, and a dropped response for earlier filters
- [x] 2.3 Replace "Load more" with the pager on the Users, Routes and Audit pages; verify with component tests that a filter returns to the first page, going back from a detail page restores the page, and a copied link offers "First page"
- [x] 2.4 Page the owned workspaces and users by plan tables; verify with component tests for more and fewer rows than one page

## 3. Finding routes and users

- [x] 3.1 Add the domain filter to the Routes page, kept in the page URL and cleared with the other filters; verify with a component test
- [x] 3.2 Show "Owner blocked" apart from "Blocked by administrator" in the routes list and on the route page; verify with component tests for each and for both at once
- [x] 3.3 Show grants in the users list; verify with component tests for a user with and without grants

## 4. Safer actions

- [x] 4.1 Confirm plan changes with the effective values that change and the billing note; verify with component tests for confirm, cancel, a grant that outweighs the plan and a plan managed by billing
- [x] 4.2 Confirm setting and removing a grant with its value before and after; verify with component tests for both, and that an invalid value still shows its message without opening the dialog
- [x] 4.3 State the routes and workspaces affected in the user block dialog; verify with a component test
- [x] 4.4 Offer Unblock for every administrator's or safety block and say what remains (design 3); verify with component tests for each admin-panel unblock scenario

## 5. Readable audit

- [x] 5.1 Describe each action's change in words, with plan names (design 7); verify with unit tests for every action in `ACTION_LABELS` and an unknown one
- [x] 5.2 Show target names on the Audit page, linking only targets that still exist; verify with component tests for a route, a deleted route and a deleted plan
- [x] 5.3 Page the history of users and routes; verify with component tests that older entries can be reached and that the count is hidden when there is more than one page
- [x] 5.4 Record a first grant without a value before (design 9); verify with a repository test for a first grant, one over an unlimited grant, and a unit test of the wording for new and older entries

## 6. Layout review

- [x] 6.1 Review every page and dialog of the running panel at 1440, 1024 and 390 px wide, with long emails, URLs and reasons; verify by listing the defects found under this task, with anything beyond a defect listed separately for a decision
  - Reviewed 2026-12-22 in headless Chromium with long emails, URLs and reasons. Defects:
    - At 390 px, a long email pushed the user page and the history past the screen edge.
    - Entitlement keys broke in the middle of a word.
    - In the routes list, a long short URL or Owner pushed the other columns out of view; in the audit list, a long administrator email did.
    - In the users list, a long block reason stretched its row; it is now cut at three lines, with the full text on hover and on the user's page.
    - The new change lines in the history took on the timeline's dots.
  - Not defects, decided 2026-12-22 to change in 6.3: on a phone the wide tables scroll sideways rather than becoming cards, and the navigation takes the top fifth of the screen.
- [x] 6.2 Fix the defects listed in 6.1; verify by viewing the affected pages again at the same widths
- [x] 6.3 Show the wide tables as cards on a phone and make the navigation compact (design 10); verify at 390 px that no list scrolls sideways, and that 1440 px is unchanged

## 7. Integration

- [x] 7.1 On the local stack, find a route by its pasted URL, block and unblock it, change a test user's plan and a grant, and block and unblock that user; verify each confirmation matches the result and the audit log reads correctly
  - Run 2026-12-22 against the rebuilt local `api` and `admin` containers, with a throwaway route and user, both deleted afterwards. The throwaway user owned no workspaces, so blocking an Owner's routes was not repeated here; that code did not change.
- [x] 7.2 Run the API tests, and `npm test` and `npm run build` in `ui/admin`; verify all pass

## Workflow follow-up

- Archive the change after implementation and review, syncing the modified specs.
