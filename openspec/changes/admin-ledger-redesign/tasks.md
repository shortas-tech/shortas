# Tasks

Every page task includes its tests and is done when the admin's test suite passes and the page has no sideways scrolling and no cut-off value at 360, 768, 1024 and 1440px.

## 1. Safety net

- [x] 1.1 Install the panel's dependencies (`npm ci` in `ui/admin`), point the mocks in `auditChange.test.ts`, `plans.test.tsx` and `tenants.test.tsx` at `config/auth`, and verify that all test files run and pass before any style changes
- [x] 1.2 Capture every page at 360 and 1440px with mock data as the baseline, and verify that each page and the confirmation dialog is in the set

## 2. Foundation

- [x] 2.1 Load Inter and JetBrains Mono, add the ledger tokens and classes to `index.css` under the dashboard's names, and verify in a browser that headings render in Inter and that pages not yet moved still work
- [x] 2.2 Add `LedgerSection`, `StatusLabel` and `Address`, with tests that an address breaks only after `/ . - =`, copies unchanged and is never a link by itself
- [x] 2.3 Add the threat names, use them wherever a threat is shown, and verify with tests that an unknown type is shown unchanged and that decisions still send the API's codes
- [x] 2.4 Update the admin part of `ui/DESIGN.md` (surfaces table and an "Admin rules" section) and verify that it matches the tokens in `index.css`

## 3. Shell and shared parts

- [x] 3.1 Build the light sidebar, the ink bar and the logo with the "Admin" label, and verify with a test that the logo link is announced as "Shortas Admin"
- [x] 3.2 Build the phone top bar and drawer, and verify with tests that Escape, the backdrop and choosing a page close it, that focus returns to the button and that the closed drawer cannot be focused
- [x] 3.3 Restyle `ConfirmDialog`, `ReasonDialog`, `SavePlanDialog` and `ChangeTable`, and verify that the focus and reason tests pass unchanged and that a long dialog keeps its buttons in reach at 360px
- [x] 3.4 Restyle `LoadState`, `NoMatch`, `Pager`, alerts and form fields, and the sign-in, error, access-denied and page-not-found screens, and verify each state in a browser

## 4. Overview and Review

- [x] 4.1 Rebuild the Overview after `mockups/overview.html`, with tests for routes waiting, none waiting, one route waiting and an API that sends no count
- [x] 4.2 Rebuild the review queue after `mockups/review.html`, with tests for several addresses, no longer flagged, evidence not known, also suspended by plan, the empty queue and an empty later page
- [x] 4.3 Verify that after a decision, and after one refused because the route has changed, the outcome is shown and the keyboard focus is not lost

## 5. Users, workspaces and plans

- [x] 5.1 Move the users list, including grants, blocked users and administrators
- [x] 5.2 Rebuild the user page after `mockups/user.html`, with tests for the order of the sections, a blocked user, your own account, another administrator, a plan managed by billing and an unknown click count
- [x] 5.3 Move the history list, and verify entries with a reason, with changes, with both and with neither
- [x] 5.4 Move the workspaces list and page, including no owner, suspended members, and invitations
- [x] 5.5 Move the plans list, the plan page and the new plan form, including the default plan, a plan linked to payment, field errors and the reasons a plan cannot be deleted

## 6. Routes, domains and audit

- [x] 6.1 Move the routes list with its filters, and verify that creation dates are visible at 1440px and that short links do not break inside a word
- [x] 6.2 Move the route page, including each kind of block, several at once, an approval, and a route whose Owner is blocked
- [x] 6.3 Move the domains list and page, including failed, pending and shared domains, each certificate state and unreadable DNS settings
- [x] 6.4 Move the audit log with its filters

## 7. Finish

- [x] 7.1 Delete the old card, badge, pill, icon tile and dark sidebar styles, and verify by searching that no component uses a deleted class and that `index.css` is shorter than before
- [x] 7.2 Compare every page with the baseline and the mockups at 360, 768, 1024 and 1440px, and verify contrast of at least 4.5:1 and visible focus on every page with only the keyboard
- [x] 7.3 Run the full test suite and a production build, and check the pages in the built container
