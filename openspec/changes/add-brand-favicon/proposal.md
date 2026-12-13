# Proposal

## Why

Shortas has no browser icon of its own. The landing page still ships Create React App's placeholder files, so shortas.com tabs, bookmarks and home-screen shortcuts show the React logo. The dashboard declares no icon at all, and its server answers `/favicon.ico` with the app's HTML, so its tabs show the browser's blank page icon. A marketer who keeps both open in a row of tabs cannot pick Shortas out, and the React logo looks unfinished on a paid product.

## What Changes

- Adopt a Shortas brand icon: a lowercase "s" with an amber dot, white on a navy rounded tile (concept 05 from the icon exploration). The "s" stands for Shortas and the dot for a conversion. One source SVG becomes the single source of truth for every icon file.
- Serve the same set of icon files from both the landing page and the dashboard: an SVG favicon, a multi-size `favicon.ico` fallback, a 180px Apple touch icon, and 192px and 512px manifest icons plus a 512px maskable icon.
- Declare those icons in both apps' `index.html` and web app manifests. The dashboard manifest also gets brand theme and background colours instead of black.
- Serve the icon files with a short cache lifetime instead of the one-year immutable rule that hashed build assets get. Without this, returning visitors would keep the old React icon for a year.
- Show the mark as the logo inside both apps. The landing page header shows the mark followed by a lowercase "shortas." wordmark with an amber dot, instead of the plain text "Shortas", and the footer's brand heading does the same. The dashboard's shared logo, used in the sidebar, the logged-out page and the invite page, shows the mark instead of the lightning bolt, and the sidebar's uppercase "SHORTAS" becomes the same "shortas." wordmark.
- Use the mark on the Shortas Keycloak pages as well: the sign-in pages' branding panel and form logo, the account and admin consoles' masthead logo (mark plus the "shortas." wordmark), and the browser tab icon of all three. The lightning bolt goes away everywhere, so a user moving from shortas.com to sign-in to the dashboard sees one logo.
- **Removal:** delete the landing page's Create React App placeholder images (`logo192.png`, `logo512.png`, the old `favicon.ico`) and the unused `src/logo.svg`.

Out of scope, as a follow-up: the docs site.

## Capabilities

### New Capabilities
- `site-icons`: the icons Shortas's own web apps (landing page and dashboard) give browsers and operating systems for tabs, bookmarks and home screens, and how those icons are served.
- `brand-logo`: how the landing page and the dashboard show the Shortas logo inside their pages.

### Modified Capabilities
- `auth-pages-branding`: adds a requirement that the Keycloak sign-in pages, account console and admin console show the Shortas mark as their logo and tab icon.

## Impact

- `ui/landing/public/`, `ui/dashboard/public/`: new icon files, updated `index.html` and `manifest.json`; placeholder images removed from the landing app.
- `ui/landing/src/logo.svg`: removed (not imported anywhere).
- `ui/landing/nginx.conf`, `ui/dashboard/nginx.conf`: a cache rule for the icon files ahead of the long-lived static-asset rule.
- A small script or documented command that generates the PNG and ICO files from the source SVG. The generated files are committed, so builds and containers need no new dependencies.
- `ui/landing/src/components/Header.tsx` and `Header.css`: the header logo, through a new landing component for the mark. `Footer.tsx` and `Footer.css`: the footer's brand heading. The shared `.visually-hidden` rule moves from `Pricing.css` to `index.css`.
- `ui/dashboard/src/components/LayoutUnified.tsx` and `DesignSystem.css`: the sidebar wordmark.
- `ui/dashboard/src/components/Logo.tsx` and its test: draws the mark; its `color` prop goes away (no caller passes it).
- `infra/custom/keycloak/keycloak-theme/template.ftl` and `resources/`: the sign-in pages' logos and a tab icon. `keycloak-theme-account` and `keycloak-theme-admin` `resources/img/`: masthead logo and favicon.
- No API, data or backend changes.
