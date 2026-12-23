# Proposal

## Why

The landing page and the dashboard share the "ledger" look: ruled sections and rows, nearly square corners, few colours. The admin panel was left out of both redesigns and still has cards, shadows, pill badges and a dark sidebar, so it no longer looks like the same product. It also has problems of its own: the routes list is cut off at 1440px, addresses break inside words, the phone menu takes the first 200px of every page, and the review queue, the one figure that needs action, looks like any other.

## What Changes

- Every admin page takes the ledger look, a little denser than the dashboard: Overview, Review, Users, Workspaces, Domains, Plans, Routes, Audit, their detail pages, the new plan form, dialogs, and the loading, empty, error and access-denied screens. Light theme only, as today.
- The sidebar becomes light like the dashboard's. An "Admin" label beside the logo and an ink bar across the top show that this is the admin panel and not the customer dashboard.
- On phones the menu opens as a drawer from a single top bar.
- The Overview starts with the routes waiting for review. The other figures follow in one ruled row instead of icon cards.
- Review entries put the evidence first and keep both decisions in one place.
- On a user's page, Block user moves below the plan and the workspaces and is no longer the loudest button. A user who is blocked is shown as such at the top, with Unblock.
- Threats are named in the customer dashboard's words, "phishing" instead of `SOCIAL_ENGINEERING`.
- Lists fit the page without scrolling sideways, and addresses break only between their parts.
- Inter is loaded. Today the panel names the font but never loads it.
- Three test files that can't run are repaired first: they still replace a sign-in module that no longer exists.
- `ui/DESIGN.md` describes the admin panel's look.

Out of scope: the API, new figures, filters or actions, a dark theme, sharing one stylesheet between the apps, the landing page, the dashboard and the Keycloak pages. Page addresses, permissions, confirmations and required reasons stay.

## Capabilities

### New Capabilities
- `admin-page-style`: what every admin page has in common: ruled sections, the mark that sets the panel apart from the dashboard, navigation on phones, addresses, threat names, colour with a meaning, contrast and keyboard use.

### Modified Capabilities
- `admin-panel`: the review queue leads the overview, blocking a user is not a user page's leading action, and lists fit the page at every width.

## Impact

- `ui/admin/src`: `index.css`, the layout, every page and shared component, and their tests. `ui/admin/public/index.html` for the font.
- `ui/DESIGN.md`.
- No API change and no new dependency.
- `mockups/` in this change holds the reference designs.
