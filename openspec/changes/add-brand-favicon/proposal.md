# Proposal

## Why

Shortas has no browser icon of its own. The landing page still ships Create React App's placeholder files, so shortas.com tabs, bookmarks and home-screen shortcuts show the React logo. The dashboard declares no icon at all, and its server answers `/favicon.ico` with the app's HTML, so its tabs show the browser's blank page icon. A marketer who keeps both open in a row of tabs cannot pick Shortas out, and the React logo looks unfinished on a paid product.

## What Changes

- Adopt a Shortas brand icon: a lowercase "s" with an amber dot, white on a navy rounded tile (concept 05 from the icon exploration). The "s" stands for Shortas and the dot for a conversion. One source SVG becomes the single source of truth for every icon file.
- Serve the same set of icon files from both the landing page and the dashboard: an SVG favicon, a multi-size `favicon.ico` fallback, a 180px Apple touch icon, and 192px and 512px manifest icons (the 512px one also maskable).
- Declare those icons in both apps' `index.html` and web app manifests. The dashboard manifest also gets brand theme and background colours instead of black.
- Serve the icon files with a short cache lifetime instead of the one-year immutable rule that hashed build assets get. Without this, returning visitors would keep the old React icon for a year.
- **Removal:** delete the landing page's Create React App placeholder images (`logo192.png`, `logo512.png`, the old `favicon.ico`) and the unused `src/logo.svg`.

Out of scope, as follow-ups: using the mark as a logo in the landing page header and the dashboard's `Logo` component, the Keycloak themes' icons (still the lightning bolt), and the docs site.

## Capabilities

### New Capabilities
- `site-icons`: the icons Shortas's own web apps (landing page and dashboard) give browsers and operating systems for tabs, bookmarks and home screens, and how those icons are served.

### Modified Capabilities
<!-- None: no existing requirement changes. -->

## Impact

- `ui/landing/public/`, `ui/dashboard/public/`: new icon files, updated `index.html` and `manifest.json`; placeholder images removed from the landing app.
- `ui/landing/src/logo.svg`: removed (not imported anywhere).
- `ui/landing/nginx.conf`, `ui/dashboard/nginx.conf`: a cache rule for the icon files ahead of the long-lived static-asset rule.
- A small script or documented command that generates the PNG and ICO files from the source SVG. The generated files are committed, so builds and containers need no new dependencies.
- No API, data or backend changes.
