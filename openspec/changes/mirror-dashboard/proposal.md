# Proposal

## Why

A link can have half of all clicks and hardly any sales, and today nobody sees that: the Dashboard ranks routes by clicks alone, and revenue per route is only inside each conversion's own page. Showing both side by side is what sets the product apart from ordinary link shorteners, so it should be the first thing a customer sees.

## What Changes

- **The link ranking.** The Dashboard's main picture becomes a mirrored ranking: each route's clicks grow to the left, its net revenue to the right, each as a share of its own total. It replaces Top Performing Routes.
- **Clicks are blue and net revenue is green** in the ranking and the charts, as on the landing page. Amounts keep the normal text colour.
- **Net revenue per day** is drawn under clicks per day, over the same dates, for the workspace and for a single route.
- **Without conversions** the ranking shows clicks alone, and one short invitation says what conversion tracking would add: an upgrade on a plan without it, or the first steps on a plan that has it.
- **Top bar instead of sidebar.** Dashboard, Routes, Domains, Clickstream and Conversions are in the top bar. Workspaces moves to the workspace menu; AI assistants, API keys, Settings, shortcuts and the theme move to the account menu.
- **Revenue on route cards**, beside their clicks.
- **The funnel on a route's page**, for its conversions.
- **Periods mean what they say.** "30 days" covers 30 days for clicks and revenue alike. Today clicks cover 31, and the preceding period overlaps by a day.
- **Two new requests** in the Management API: revenue per route and revenue per day, across a workspace's conversions.

Removed from the Dashboard: the visitors, human, bot, countries and device columns of Top Performing Routes. Visitors, human and bot clicks, countries and devices stay on each route's own page.

Not part of this change:

- Sorting the Routes page by clicks or revenue.
- Renaming "routes" to "links" in the dashboard.
- The public API and the AI assistant tools.
- New layouts for the other dashboard pages. They get the top bar and keep their content.

## Capabilities

### New Capabilities

- `link-ranking`: the Dashboard's comparison of each route's clicks with its revenue: what it counts, how it is sorted, and what it shows without conversions.

### Modified Capabilities

- `click-analytics-views`: order of the Dashboard's sections, its key figures, the days a period covers; Top Performing Routes is removed.
- `conversion-analytics`: revenue per route and per day across conversions; the Dashboard's conversion figures and invitation; the funnel on a route's page.
- `routes-page`: revenue on route cards.
- `dashboard-page-layout`: pages line up with the top bar instead of the sidebar; where each page is found.
- `dashboard-mobile-layout`: navigation and account menu on narrow screens.
- `brand-logo`: the logo is in the top bar.
- `dashboard-page-style`: green also marks net revenue in bars and charts; examples that name the sidebar or Top Performing Routes.

## Impact

- `ui/dashboard`: app shell, Dashboard, route analytics, route cards, periods.
- `api`: two requests in the conversion statistics, and their documentation.
- `redirect/click-aggregator-api`: one more kind of conversion statistics. No new tables and no migration.
- `docs/develop/management-api.md`, `docs/develop/click-journey.html`, the guide's pages and screenshots that show the dashboard.
- `ui/DESIGN.md`: the dashboard rules. The look stays the Shortas ledger, with its typefaces; one colour is added, for revenue bars.
