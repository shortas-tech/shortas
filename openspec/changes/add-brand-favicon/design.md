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

**Non-Goals:**
- Tuning a separate pixel-hinted 16px drawing. If the 16px result proves blurry in review, that becomes a follow-up.
- A shared package or build step linking the two apps' `public/` folders.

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

## Risks / Trade-offs

- [The navy tile blends into a dark tab bar, so only the white "s" and the amber dot stand out] → Accepted. The canvas review showed the glyph reads well on dark tabs, and the tile still marks the icon's edge on light tabs.
- [The glyph is drawn by stroke and gets thin at 16px] → The stroke is 3 of 32 units (1.5px at 16px). Check `favicon.ico`'s 16px frame by eye before merging, and raise the stroke to 3.4 if it smears.
- [nginx drops server-level `add_header` security headers in any location that sets its own `add_header`] → The new locations use only `expires`, which leaves the inherited headers alone. Do not add `add_header` to them.
- [Browsers cache favicons separately from the HTTP cache, notably Chrome and Safari for bookmarks] → Existing visitors may see the React icon in bookmarks for some time even with short HTTP caching. This is accepted; it clears when the bookmark is revisited.

## Migration Plan

Ship both apps' images together. Rollback is a revert of the change. No data, configuration or other services are involved.
