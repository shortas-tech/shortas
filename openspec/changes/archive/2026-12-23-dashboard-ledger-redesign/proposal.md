# Proposal

## Why

The dashboard gives everything the same weight. The Dashboard page opens with nine equal cards, net revenue last, and on a phone its chart starts about 1,550px down. Other pages stack cards inside cards, and several are hard to use on a phone: the QR designer, the click events and the conversion event log are cut off at 360px, and domain names break into four lines. The landing page now has a clear "ledger" look, so the two no longer feel like one product.

## What Changes

- Every dashboard page takes the ledger look: ruled sections and rows instead of cards, large key figures, fewer icons and colours. This covers the app shell, Dashboard, Routes with its analytics, comparison, forms and QR designer, Domains, Workspaces, Clickstream, Conversions, AI assistants, Settings, setup, invitations, and the logged-out, suspended and sign-in error pages.
- On the Dashboard and route analytics, choosing Clicks, Sessions, Visitors, Human or Bot redraws the chart with that figure. Today the chart only shows clicks.
- On the Dashboard, Clicks joins Sessions, Visitors, Human and Bot in one row of tabs above the chart. Net revenue, Conversions, Sessions per click and Active Routes sit to the right of the chart. Green and red are kept for change and status, so net revenue uses the normal text colour.
- Route analytics uses the same row of tabs, with the route's Conversions at its end.
- Hours in the activity heatmap can be pointed at and selected to see their clicks.
- Needs Attention moves beside the chart, under those figures, so it does not separate the tabs from the chart.
- The route form shows the resulting short address, shows what cannot be changed as plain text, and shows each closed section's current value.
- DNS instructions start open for domains that are not verified.
- The Clickstream shows every field without a table that scrolls sideways or a scrolling box inside the page.
- No page is cut off at 360px. Tables become stacked rows on phones.
- The GitHub link is removed from the footer.
- `ui/DESIGN.md` describes the dashboard's new look.

Out of scope: the API, new figures or features, the landing page, the admin panel, and the Keycloak sign-in and account pages.

## Capabilities

### New Capabilities
- `dashboard-page-style`: what every dashboard page has in common in how it presents content: ruled sections, colour with a meaning, readable contrast, keyboard use, and one look for pages outside the app shell.

### Modified Capabilities
- `dashboard-page-layout`: the narrow pages' width is described without cards and now covers the forms; the footer's links are defined, without GitHub.
- `dashboard-mobile-layout`: every page, not only some, fits a 360px viewport, and tables stack there.
- `click-analytics-views`: the switchable chart, the figures around it, the place of Needs Attention, and the Clickstream's events.
- `routes-page`: routes are ruled rows in the List layout, the analytics header spacing changes, and the route form and QR designer get requirements of their own.
- `custom-domain-verification`: DNS instructions start open while a domain is not verified.
- `conversion-analytics`: the leading key figures and trends that share one section.

## Impact

- `ui/dashboard/src/components`: `DesignSystem.css`, the shell, every page component and its CSS, and their tests. Routes, API calls and saved data stay the same.
- The chart uses daily figures the API already returns. No API change and no new dependency.
- `ui/DESIGN.md`.
- The active change `cognito-sign-in` also edits the account-security link in Settings. Whichever merges second keeps the other's change.
- `mockups/` in this change holds the reference designs.
