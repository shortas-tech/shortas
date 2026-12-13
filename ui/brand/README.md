# Shortas brand mark

The Shortas mark is a white lowercase "s" followed by an amber dot, on a navy
rounded tile. The "s" stands for Shortas, the dot for a conversion.

| Part  | Value |
|-------|-------|
| Tile  | `#0f172a`, 32 × 32 units, corner radius 7 |
| "s"   | `#ffffff` stroke, width 3, round caps and joins |
| Dot   | `#f59e0b`, radius 2.6 at (23, 21.5) |

## Source

[`shortas-icon.svg`](shortas-icon.svg) is the only source of the mark. Change
it here, never in the generated files.

Two components draw the same geometry inline, so they need the same edit when
the mark changes:

- `ui/landing/src/components/BrandMark.tsx` (landing page header)
- `ui/dashboard/src/components/Logo.tsx` (dashboard sidebar, logged-out and
  invitation pages)

Both add a faint white ring inside the tile so its edge shows on dark
backgrounds. The icon files leave the ring out.

## Regenerating the icons

Needs `rsvg-convert` (librsvg) and ImageMagick 7 (`magick`). From the repository
root:

```sh
ui/brand/generate-icons.sh
```

It writes the same files into `ui/landing/public/` and `ui/dashboard/public/`:

| File | Size | Notes |
|------|------|-------|
| `favicon.svg` | vector | a copy of the source |
| `favicon.ico` | 16, 32, 48 | for browsers without SVG icons and for `/favicon.ico` requests |
| `apple-touch-icon.png` | 180 | full-bleed square; iOS rounds the corners |
| `icon-192.png`, `icon-512.png` | 192, 512 | manifest icons, rounded tile |
| `icon-maskable-512.png` | 512 | full-bleed, glyph at 80% so launchers can crop it to any shape |

The output is deterministic: running the script again without changing the
source leaves the committed files unchanged. Commit the generated files;
builds and containers do not run the script.

## Small sizes

At 16px the 3-unit stroke still reads as "s." on light and dark tab bars. A
heavier 3.4-unit stroke was compared and was no clearer, so the stroke stays
at 3.
