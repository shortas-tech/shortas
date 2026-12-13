# Design

## Context

See proposal.md for why. Current state:

- `ui/landing` and `ui/dashboard` are separate Create React App builds. Each copies its own `public/` folder into the image, and nginx serves it with `try_files $uri $uri/ /index.html`, so any missing file comes back as the app's HTML with status 200. That is why the dashboard answers `/favicon.ico` with HTML.
- Both `nginx.conf` files have one regex location for `js|css|png|jpg|jpeg|gif|ico|svg|woff|woff2|ttf|eot` with `expires 1y` and `Cache-Control: public, immutable`. Only files under `/static/` have content hashes in their names; files in `public/` keep fixed names.
- The landing `index.html` already links `favicon.ico`, `logo192.png` (as the Apple touch icon) and `manifest.json`, all Create React App placeholders. The dashboard links only `manifest.json`, whose `icons` list is empty and whose `theme_color` is `#000000`.
- The mark was chosen from the exploration canvas (concept 05). It is drawn on a 32-unit grid:
  - tile: `rect 0 0 32 32`, `rx 7`, navy `#0f172a`
  - "s": stroke `#ffffff`, width 3, round caps and joins, path `M18.5 13.2c-.8-1.2-2.1-1.8-3.6-1.8-2 0-3.5 1-3.5 2.6 0 3.6 7.3 2 7.3 5.9 0 1.7-1.6 2.8-3.8 2.8-1.7 0-3.1-.7-3.8-1.9`
  - dot: circle at `cx 23`, `cy 21.5`, `r 2.6`, fill amber `#f59e0b`

## Goals / Non-Goals

**Goals:**
- One source SVG; every raster is generated from it, so the mark cannot drift between files or apps.
- Builds and containers need no image tooling: the generated files are committed.
- The in-page logo uses the same geometry as the icon files, drawn inline as SVG so it scales sharply and needs no extra request.

**Non-Goals:**
- Tuning a separate pixel-hinted 16px drawing. If the 16px result proves blurry in review, that becomes a follow-up.
- A shared package or build step linking the two apps' `public/` folders.
- A shared React component across the two apps: they are separate builds with no shared source folder, so each gets its own small component.

## Decisions

**Source of truth at `ui/brand/`.** `ui/brand/shortas-icon.svg` holds the mark, and `ui/brand/generate-icons.sh` writes the outputs into both `ui/landing/public/` and `ui/dashboard/public/`. Alternative considered: symlinks from each `public/` to one file. Each app's Docker build context is its own folder, so a symlink pointing outside it breaks in the image. Two committed copies plus a generator avoid that.

**File set and names** (identical in both apps):

| File | Size | Made from | Used by |
|---|---|---|---|
| `favicon.svg` | vector | the source, copied as is | `<link rel="icon" type="image/svg+xml">` |
| `favicon.ico` | 16, 32, 48 | rendered rounded tile | `<link rel="icon" sizes="32x32">`, `/favicon.ico` requests |
| `apple-touch-icon.png` | 180 | full-bleed square tile (iOS rounds the corners itself) | `<link rel="apple-touch-icon">` |
| `icon-192.png`, `icon-512.png` | 192, 512 | rounded tile, transparent corners | manifest, `purpose: any` |
| `icon-maskable-512.png` | 512 | full-bleed navy square, glyph scaled into the central 80% safe zone | manifest, `purpose: maskable` |

A separate maskable file instead of `purpose: "any maskable"` on one image: Chrome warns against the combined value, because the "any" rendering would then show a hard-edged square.

The full-bleed variants come from the same source with the tile's `rx` set to 0, and for the maskable one the glyph group scaled to 0.8 around the centre. The script applies these as variants of the source, so the glyph is still drawn only once.

**Tooling: `rsvg-convert` for PNGs, ImageMagick for the ICO.** Both are standard packages. Only whoever regenerates the icons needs them, never CI or Docker. Alternative: a Node package such as `sharp` or `favicons` in one app's dependencies. That adds a dependency to an app for a one-off job.

**HTML.** Each `index.html` declares, in this order: the SVG icon, the ICO with `sizes="32x32"` (so browsers without SVG support take it instead of the SVG), the Apple touch icon, the manifest. The landing page's `theme-color` meta (`#0f172a`) already matches the tile. The dashboard gains the same meta.

**Manifests.** Both list the three PNG icons above. `theme_color` `#0f172a` and `background_color` `#ffffff` in both. The landing manifest drops its ICO entry and its old `#667eea` theme colour.

**nginx.** Add an exact-match location for each icon path and the manifest, `location = /favicon.ico { expires 1d; }` and so on. Exact-match locations win over the regex static rule regardless of order, so the long-lived rule for `/static/` is untouched. `expires 1d` sets `Cache-Control: max-age=86400` without `immutable`.

**In-page mark as inline SVG components.** The dashboard's existing `Logo` keeps its name, file and `size`/`className` props, so its three callers (sidebar 22px, logged-out page 32px, invitation page 28px) need no change. It now draws the tile, the "s" and the dot in fixed brand colours. Its `color` prop is removed, since a brand mark should not be recoloured and no caller passes one. The landing page gets its own `BrandMark` component with the same geometry. Both are `aria-hidden`: the surrounding link or heading carries the accessible name. Alternative considered: `<img src="/favicon.svg">`. That costs a request, and an `<img>` can't be styled for the dark-background edge below.

**Edge on dark backgrounds: a hairline ring inside the tile.** The in-page tile adds a 1-unit inner stroke of white at about 14% opacity. On the landing page (`#0a0f1d`, `#0f172a`) and the dashboard's dark theme (`#18181b`) it outlines the tile. On the light theme's white it blends away, so the spec's "no visible outline" holds. The ring is in the components only; the favicon files stay without it, since browser tab bars do not need it and it would muddy 16px. Alternative considered: a lighter tile (`#1e293b`) in dark contexts. That makes the mark's colour depend on the theme, while a ring keeps one tile colour everywhere.

**Landing wordmark as styled text.** "shortas" is live text in the header's existing font (weight 800, existing letter spacing), followed by a `.` in amber `#f59e0b` wrapped in a span. The link gets `aria-label="Shortas"` so assistive technology reads the name once. Text rather than an outlined SVG wordmark keeps it crisp, selectable and sized by the existing CSS.

**Landing footer wordmark.** The footer's `<h3>Shortas</h3>` keeps its heading element and size, and holds `BrandMark` plus the "shortas." wordmark, both `aria-hidden`, and a visually hidden "Shortas" as the heading's accessible text. Real hidden text rather than `aria-label`, because screen readers announce a heading by its content and handle `aria-label` on headings unevenly. The `.visually-hidden` rule, until now only in `Pricing.css`, moves to `index.css` since two components use it.

**Dashboard sidebar wordmark.** The sidebar's `SHORTAS` text becomes "shortas" plus an amber `.` span, styled like the landing wordmark (no wide letter spacing, slight negative tracking), with `aria-label="Shortas"` on the link and the wordmark `aria-hidden`, as in the landing header. The text keeps the theme's primary text colour, so it works in light and dark; only the dot is fixed amber. The Keycloak console mastheads use the same wordmark (see below).

**Keycloak pages.** Three themes are mounted into Keycloak from `infra/custom/keycloak/`: `keycloak-theme` (sign-in pages, a custom `template.ftl`), `keycloak-theme-account` and `keycloak-theme-admin` (both set `logo` and `favIcon` in `theme.properties`).
- *Tab icon:* the generator also copies `favicon.svg` to `resources/img/favicon.svg` in all three themes, replacing the bolt icon in the account and admin themes. The sign-in template's own `<head>` declares no icon today, so it gains `<link rel="icon" type="image/svg+xml" href="${url.resourcesPath}/img/favicon.svg">`. SVG only: these pages are for signed-in users and operators on current browsers, and Keycloak serves no `/favicon.ico` of ours.
- *Sign-in logos:* the two inline bolts in `template.ftl` (56px on the dark branding panel, 36px above the form on narrow screens) become the inline mark with the inner ring, like the app components. The form logo's muted text colour no longer applies, since the mark has fixed colours.
- *Console mastheads:* `shortas-logo.svg` (identical in both console themes) keeps its 148×28 frame and draws the mark at 28px in place of the bolt, followed by the "shortas." wordmark (weight 800, slight negative tracking, the dot in amber) instead of "SHORTAS". That matches the landing header and dashboard sidebar. It is SVG text, so it uses Inter where the console loads it and falls back to Helvetica Neue or Arial. The consoles stay light (`darkMode=false`), so the ring is not needed there and is left out.

The brand README lists these copies along with the two app components.

## Risks / Trade-offs

- [The mark's geometry now exists in several places: the source SVG, two app components, the sign-in template and the console logo] → Each copy carries a comment naming `ui/brand/shortas-icon.svg` as the source, and the brand README lists every copy as a place to update when the mark changes. Theme favicons are written by the generator, not copied by hand.

- [The navy tile blends into a dark tab bar, so only the white "s" and the amber dot stand out] → Accepted. The canvas review showed the glyph reads well on dark tabs, and the tile still marks the icon's edge on light tabs.
- [The glyph is drawn by stroke and gets thin at 16px] → The stroke is 3 of 32 units (1.5px at 16px). Check `favicon.ico`'s 16px frame by eye before merging, and raise the stroke to 3.4 if it smears.
- [nginx drops server-level `add_header` security headers in any location that sets its own `add_header`] → The new locations use only `expires`, which leaves the inherited headers alone. Do not add `add_header` to them.
- [Browsers cache favicons separately from the HTTP cache, notably Chrome and Safari for bookmarks] → Existing visitors may see the React icon in bookmarks for some time even with short HTTP caching. This is accepted; it clears when the bookmark is revisited.

## Migration Plan

Ship both apps' images together. Rollback is a revert of the change. No data, configuration or other services are involved.
