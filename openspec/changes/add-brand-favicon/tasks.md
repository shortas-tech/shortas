# Tasks

## 1. Brand source and generator

- [x] 1.1 Add `ui/brand/shortas-icon.svg` with the mark exactly as in design.md (navy rounded tile, white "s" stroke, amber dot), and verify it renders as the canvas's concept 05 by opening it in a browser
- [x] 1.2 Add `ui/brand/generate-icons.sh` that writes `favicon.svg`, `favicon.ico` (16/32/48), `apple-touch-icon.png` (180, full-bleed), `icon-192.png`, `icon-512.png` and `icon-maskable-512.png` (full-bleed, glyph in the central 80%) into both apps' `public/` folders using `rsvg-convert` and ImageMagick. Verify by running it twice: the second run leaves `git status` unchanged, and `file` reports the expected sizes for each output
- [x] 1.3 Add `ui/brand/README.md` saying what the mark is, which file is the source, how to regenerate the icons, and which components copy its geometry (the landing `BrandMark` and the dashboard `Logo`), and verify the documented command reproduces the committed files
- [x] 1.4 Check the 16px frame of `favicon.ico` by eye on a light and a dark background. If the "s" smears, raise the stroke width per design.md and regenerate; record the outcome in the README

## 2. Landing page

- [x] 2.1 Run the generator for the landing app; delete `ui/landing/public/logo192.png`, `ui/landing/public/logo512.png` and `ui/landing/src/logo.svg`; verify `npm run build` in `ui/landing` succeeds and `grep -r "logo192\|logo512\|logo.svg" ui/landing/src ui/landing/public` finds nothing
- [x] 2.2 Update `ui/landing/public/index.html` to declare the SVG icon, the ICO with `sizes="32x32"`, `apple-touch-icon.png` and the manifest, in that order; verify the built `build/index.html` contains all four links
- [x] 2.3 Update `ui/landing/public/manifest.json`: the three PNG icons (`icon-maskable-512.png` with `purpose: maskable`), `theme_color` `#0f172a`, `background_color` `#ffffff`, no ICO entry; verify it parses as JSON and every listed `src` exists in `public/`
- [x] 2.4 Add a cache rule to `ui/landing/nginx.conf` for `/favicon.svg`, `/favicon.ico`, `/apple-touch-icon.png`, the three `/icon-*.png` files and `/manifest.json` (exact-match locations, `expires 1d`, no `add_header`); verify with `nginx -t` in the landing image and with `curl -I` against a local container: icons answer `max-age=86400` without `immutable`, and a `/static/js/*.js` file still answers one year and `immutable`

## 3. Dashboard

- [x] 3.1 Run the generator for the dashboard app; verify `ui/dashboard/public/` holds the six icon files and `npm run build` in `ui/dashboard` succeeds
- [x] 3.2 Update `ui/dashboard/public/index.html` with the same four links and a `theme-color` meta of `#0f172a`; verify the built `build/index.html` contains them
- [x] 3.3 Update `ui/dashboard/public/manifest.json` with the three PNG icons, `theme_color` `#0f172a` and `background_color` `#ffffff`; verify it parses and every listed `src` exists
- [x] 3.4 Add the same cache rule to `ui/dashboard/nginx.conf`, keeping the `/api` location unchanged; verify with `nginx -t` and `curl -I` as in 2.4. Also verify `curl -I /favicon.ico` answers `image/x-icon` (or `image/vnd.microsoft.icon`), not `text/html`

## 4. Landing header logo

- [x] 4.1 Add `ui/landing/src/components/BrandMark.tsx`: inline SVG of the mark with the hairline inner ring from design.md, `aria-hidden`, a `size` prop, and a comment naming the source SVG. Add a test that it renders at the given size, is `aria-hidden`, and draws the tile, "s" and dot in the brand colours
- [x] 4.2 In `Header.tsx`, replace the plain "Shortas" logo text with `BrandMark` followed by "shortas" and an amber `.` span, with `aria-label="Shortas"` on the link; adjust `.logo` in `Header.css` to lay them out in a row. Update `Header.test.tsx` so the logo is found by its accessible name "Shortas", and verify the landing tests pass
- [x] 4.3 Check the header at 360px, 768px and 1440px widths; verify the logo stays on one line and does not overlap the menu button or navigation

## 5. Dashboard logo

- [x] 5.1 Rewrite `ui/dashboard/src/components/Logo.tsx` to draw the mark (tile, "s", dot, hairline ring) in fixed colours, keeping the `size` and `className` props and removing `color`; mark it `aria-hidden` and add the source comment. Update `Logo.test.tsx` for the new output and verify the dashboard tests and `tsc` pass
- [x] 5.2 Check the sidebar, the logged-out page and an invitation page in both the light and dark themes; verify the mark shows at each size, and that the ring outlines the tile in dark theme and is not noticeable in light theme

## 6. Integration check

- [x] 6.1 With both containers running locally, open the landing page and the dashboard side by side in Chrome and Firefox, on light and dark themes; verify both tabs show the same Shortas icon and each page's logo matches it. In Chrome DevTools, verify Application > Manifest shows the icons and reports no maskable warnings

## 7. Keycloak pages

- [x] 7.1 Extend `ui/brand/generate-icons.sh` to also write `favicon.svg` into `resources/img/` of the three Keycloak themes, and list those copies, the sign-in template and the console logo in `ui/brand/README.md`; verify two runs leave identical output and the account and admin `favicon.svg` are now the mark
- [x] 7.2 In `keycloak-theme/template.ftl`, declare the SVG tab icon and replace both inline bolts with the mark (with the inner ring); verify no `polygon` bolt remains in `infra/custom/keycloak`
- [x] 7.3 Redraw `shortas-logo.svg` in the account and admin themes as the mark plus "SHORTAS"; verify both files are identical and render with `rsvg-convert`
- [x] 7.4 Start a throwaway Keycloak 26.8.2 on a spare port with this branch's themes and the realm export, and check the sign-in page at desktop and phone widths, the account console masthead and the admin console masthead; verify each shows the mark and declares the mark as its tab icon

## 8. Dashboard sidebar wordmark

- [x] 8.1 In `LayoutUnified.tsx`, replace the sidebar's "SHORTAS" text with "shortas" and an amber `.` span, `aria-label="Shortas"` on the logo link and the wordmark `aria-hidden`; update `.sidebar-logo-text` in `DesignSystem.css` (lowercase tracking, `.sidebar-logo-dot` amber). Add a test that the sidebar logo link is named "Shortas" and shows "shortas.", and verify the dashboard tests and `tsc` pass
- [x] 8.2 Check the sidebar in light and dark themes and in the narrow-viewport drawer; verify the wordmark fits beside the mark and the drawer's close button without truncation

## 9. Keycloak masthead wordmark

- [x] 9.1 Redraw `shortas-logo.svg` in the account and admin themes as the mark plus the "shortas." wordmark with an amber dot, and update the brand README's description of it; verify both files are identical and render within the 148×28 frame with `rsvg-convert`
- [x] 9.2 Start a throwaway Keycloak 26.8.2 with this branch's themes and sign in to the account console and the admin console; verify each masthead shows the mark and "shortas." without clipping

## 10. Landing footer wordmark

- [x] 10.1 Move `.visually-hidden` from `Pricing.css` to `index.css`; in `Footer.tsx`, make the brand heading `BrandMark` plus "shortas" and an amber `.` span (both `aria-hidden`) with a visually hidden "Shortas"; adjust `.footer-logo h3` in `Footer.css` for the row. Add a test that the footer has a heading named "Shortas" showing the mark and "shortas.", and verify the landing tests, `tsc` and the Pricing tests pass
- [x] 10.2 Check the footer at 360px and 1440px; verify the mark and wordmark sit on one line above the tagline and the pricing section's hidden text stays hidden

## Workflow follow-up

- Follow-up change, out of scope here: brand the docs site.
- Archive the change once it is deployed and the icons are confirmed in production.
