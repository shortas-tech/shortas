# Tasks

## 1. Figures across conversions

- [ ] 1.1 Add the kind `route-totals` to the click aggregator; verify with a ClickHouse test covering two routes, a sale without a click, a refund and a click before the period
- [ ] 1.2 Add `conversions/stats/routes` to the Management API with its orders, currency, limit and named routes; verify tests cover each order, the filling up to the limit, two currencies, trackable clicks shared by two conversions, and a route of another workspace
- [ ] 1.3 Add `conversions/stats/daily` for a workspace and one route; verify that days without sales are zero and the days add up to the summary
- [ ] 1.4 Refuse both for non-members and while analytics are paused; verify with the workspace request tests
- [ ] 1.5 Verify on the local stack that routes plus the part without a route equal `conversions/stats/summary` in every currency
- [ ] 1.6 Load test with 50 conversions and 1,000 routes over 90 days; verify both answer in under 1 second and write the numbers into design.md
- [ ] 1.7 Describe both requests in `docs/develop/management-api.md` and Swagger; verify the examples run

## 2. Periods

- [ ] 2.1 Add `utils/period.ts` and use it on the Dashboard, route analytics, Routes page and conversions; verify tests cover 24H, 30 days, the preceding period and a time zone ahead of UTC
- [ ] 2.2 Show the period's dates on the Dashboard and route analytics; verify clicks and conversions are requested for the same days

## 3. Top bar

- [ ] 3.1 Replace the sidebar above 900px with the top bar and move the other pages to the two menus; verify tests cover the current page, the lock marks and every shortcut
- [ ] 3.2 Add New route with the rules for limits and read-only workspaces; verify both cases in tests
- [ ] 3.3 Line up every page with the top bar; verify at 901, 1024, 1440 and 1920px that titles start below the logo and the bar stays on one line with a long workspace name
- [ ] 3.4 Update the drawer and the account menu for narrow screens; verify at 360px and with the keyboard alone
- [ ] 3.5 Update the dashboard rules in `ui/DESIGN.md`; verify it no longer describes a dashboard sidebar

## 4. Dashboard

- [ ] 4.1 Add `--bar-revenue` for both themes to `DesignSystem.css` and the rule for it to `ui/DESIGN.md`; verify with a test that it has a contrast of at least 3:1 on the page, tinted panels and dialogs in both themes
- [ ] 4.2 Build the ranking with its orders, the line for sales without a click and the phone layout; verify tests cover the scenarios of `link-ranking`, and the keyboard by hand
- [ ] 4.3 Add the currency choice for all revenue on the page; verify with a workspace that has EUR and USD
- [ ] 4.4 Put the key figures and Needs Attention above the ranking and remove Top Performing Routes; verify the order of sections, and six rows visible at 1440 by 900px
- [ ] 4.5 Draw net revenue per day in green below the clicks; verify pointing, tapping and arrow keys show both amounts
- [ ] 4.6 Show clicks alone without conversions, with the two invitations and Hide; verify as Owner and as Member on Free and Pro, and that no €0 appears
- [ ] 4.7 Handle loading, failure and paused analytics; verify the rest of the page works when only the ranking fails

## 5. Routes

- [ ] 5.1 Show conversions and net revenue on route cards; verify cards appear before the figures, and that a failure does not show zero
- [ ] 5.2 Add net revenue per day and the funnel to route analytics; verify with a route covered by two conversions and one covered by none

## 6. Guide

- [ ] 6.1 Update the guide's pages that say where to find something, and explain the ranking, the day of a sale and revenue per click; verify every path by following it in the dashboard
- [ ] 6.2 Take the pictures again and update `docs/develop/click-journey.html`; verify the guide builds and its pictures match the dashboard

## 7. Together

- [ ] 7.1 On the local stack click a route, send a sale for that click and refund part of it; verify the ranking, chart, route card and route page agree after each step
- [ ] 7.2 Check every dashboard page in both themes at 360, 1024 and 1440px; verify no sideways scrolling, text contrast of 4.5:1 and no script errors
