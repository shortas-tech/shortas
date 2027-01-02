# Proposal

## Why

The product's point is that clicks and sales often tell different stories, but today nothing in its look says so: clicks are cobalt, revenue is green on the landing page and plain text in the dashboard. The Duet look gives each its own colour everywhere. It comes first, so that the new pages that follow are built only once.

## What Changes

- Clicks are always petrol and revenue is always lime, on the landing page, the dashboard, the admin panel and the guide.
- Conversions and other counts keep the normal text colour. Red is left for errors, falls, blocked things and destructive actions, always with a word or sign.
- Green no longer marks a good status or a rise. Those use the normal text colour with their word or sign, so that only revenue is green.
- Main buttons are ink instead of cobalt.
- New typefaces, still served from our own addresses: Bricolage Grotesque for headings and large figures, DM Sans for text. JetBrains Mono stays for addresses and code.
- The same colours and typefaces on the sign-in pages and the account and admin consoles of Keycloak.
- The guide's diagrams and pictures, and the landing page's sharing image, follow the new look.

Not part of this change:

- The name, logo, browser icons and addresses. They follow with the rebrand to Campanto.
- Page layouts. The dashboard's follow in `mirror-dashboard`, the landing page's in a later change.
- The AWS sign-in page, because AWS is paused.

## Capabilities

### New Capabilities

- `figure-colours`: which colour clicks, revenue and other figures have on every surface, and how they stay readable without colour.

### Modified Capabilities

- `dashboard-page-style`: green and red no longer share the meaning of a change or a status; revenue has its own colour.
- `admin-page-style`: green no longer marks a status.
- `web-fonts`: pages use the new typefaces.

## Impact

- `ui/landing`, `ui/dashboard`, `ui/admin` and `ui/docs`: colour and font definitions, and the few colours written outside them.
- `infra/custom/keycloak`: the three themes and their fonts. Every Hetzner setup uses them.
- `ui/DESIGN.md`, the guide's diagrams and screenshots.
- New packages `@fontsource-variable/dm-sans` and `@fontsource-variable/bricolage-grotesque` (OFL licence). Inter and Plus Jakarta Sans are removed.
- No API, database or service changes.
