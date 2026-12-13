# Tasks

## 1. Brand source and generator

- [ ] 1.1 Add `ui/brand/shortas-icon.svg` with the mark exactly as in design.md (navy rounded tile, white "s" stroke, amber dot), and verify it renders as the canvas's concept 05 by opening it in a browser
- [ ] 1.2 Add `ui/brand/generate-icons.sh` that writes `favicon.svg`, `favicon.ico` (16/32/48), `apple-touch-icon.png` (180, full-bleed), `icon-192.png`, `icon-512.png` and `icon-maskable-512.png` (full-bleed, glyph in the central 80%) into both apps' `public/` folders using `rsvg-convert` and ImageMagick. Verify by running it twice: the second run leaves `git status` unchanged, and `file` reports the expected sizes for each output
- [ ] 1.3 Add `ui/brand/README.md` saying what the mark is, which file is the source and how to regenerate the icons, and verify the documented command reproduces the committed files
- [ ] 1.4 Check the 16px frame of `favicon.ico` by eye on a light and a dark background. If the "s" smears, raise the stroke width per design.md and regenerate; record the outcome in the README

## 2. Landing page

- [ ] 2.1 Run the generator for the landing app; delete `ui/landing/public/logo192.png`, `ui/landing/public/logo512.png` and `ui/landing/src/logo.svg`; verify `npm run build` in `ui/landing` succeeds and `grep -r "logo192\|logo512\|logo.svg" ui/landing/src ui/landing/public` finds nothing
- [ ] 2.2 Update `ui/landing/public/index.html` to declare the SVG icon, the ICO with `sizes="32x32"`, `apple-touch-icon.png` and the manifest, in that order; verify the built `build/index.html` contains all four links
- [ ] 2.3 Update `ui/landing/public/manifest.json`: the three PNG icons (`icon-maskable-512.png` with `purpose: maskable`), `theme_color` `#0f172a`, `background_color` `#ffffff`, no ICO entry; verify it parses as JSON and every listed `src` exists in `public/`
- [ ] 2.4 Add a cache rule to `ui/landing/nginx.conf` for `/favicon.svg`, `/favicon.ico`, `/apple-touch-icon.png`, the three `/icon-*.png` files and `/manifest.json` (exact-match locations, `expires 1d`, no `add_header`); verify with `nginx -t` in the landing image and with `curl -I` against a local container: icons answer `max-age=86400` without `immutable`, and a `/static/js/*.js` file still answers one year and `immutable`

## 3. Dashboard

- [ ] 3.1 Run the generator for the dashboard app; verify `ui/dashboard/public/` holds the six icon files and `npm run build` in `ui/dashboard` succeeds
- [ ] 3.2 Update `ui/dashboard/public/index.html` with the same four links and a `theme-color` meta of `#0f172a`; verify the built `build/index.html` contains them
- [ ] 3.3 Update `ui/dashboard/public/manifest.json` with the three PNG icons, `theme_color` `#0f172a` and `background_color` `#ffffff`; verify it parses and every listed `src` exists
- [ ] 3.4 Add the same cache rule to `ui/dashboard/nginx.conf`, keeping the `/api` location unchanged; verify with `nginx -t` and `curl -I` as in 2.4. Also verify `curl -I /favicon.ico` answers `image/x-icon` (or `image/vnd.microsoft.icon`), not `text/html`

## 4. Integration check

- [ ] 4.1 With both containers running locally, open the landing page and the dashboard side by side in Chrome and Firefox, on light and dark themes; verify both tabs show the same Shortas icon. In Chrome DevTools, verify Application > Manifest shows the icons and reports no maskable warnings

## Workflow follow-up

- Follow-up changes, out of scope here: use the mark as the logo in the landing page header and the dashboard's `Logo` component, and replace the Keycloak themes' lightning-bolt icons.
- Archive the change once it is deployed and the icons are confirmed in production.
