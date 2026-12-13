#!/usr/bin/env bash
# Generate the Shortas browser and home-screen icons from shortas-icon.svg
# into the landing page's and the dashboard's public/ folders.
# Needs rsvg-convert (librsvg) and ImageMagick 7 (`magick`). See README.md.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
src="$here/shortas-icon.svg"
targets=("$here/../landing/public" "$here/../dashboard/public")

for tool in rsvg-convert magick; do
  command -v "$tool" >/dev/null || { echo "missing $tool" >&2; exit 1; }
done

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Variants of the one source: full-bleed square (iOS rounds it itself), and
# maskable (full-bleed, glyph scaled to 80% around the centre so launchers
# can crop to any shape without clipping it).
sed 's/ rx="7"//' "$src" > "$work/full.svg"
sed -e 's/ rx="7"//' \
    -e 's|<g id="glyph">|<g id="glyph" transform="translate(3.2 3.2) scale(0.8)">|' \
    "$src" > "$work/maskable.svg"

png() { rsvg-convert -w "$2" -h "$2" "$1" -o "$3"; }

png "$src" 16 "$work/16.png"
png "$src" 32 "$work/32.png"
png "$src" 48 "$work/48.png"
png "$work/full.svg" 180 "$work/apple-touch-icon.png"
png "$src" 192 "$work/icon-192.png"
png "$src" 512 "$work/icon-512.png"
png "$work/maskable.svg" 512 "$work/icon-maskable-512.png"
magick "$work/16.png" "$work/32.png" "$work/48.png" "$work/favicon.ico"

for dir in "${targets[@]}"; do
  cp "$src" "$dir/favicon.svg"
  cp "$work/favicon.ico" "$work/apple-touch-icon.png" \
     "$work/icon-192.png" "$work/icon-512.png" "$work/icon-maskable-512.png" "$dir/"
  echo "wrote icons to $(cd "$dir" && pwd)"
done

# Keycloak themes (sign-in pages, account and admin consoles): SVG tab icon only.
keycloak="$here/../../infra/custom/keycloak"
for theme in keycloak-theme keycloak-theme-account keycloak-theme-admin; do
  mkdir -p "$keycloak/$theme/resources/img"
  cp "$src" "$keycloak/$theme/resources/img/favicon.svg"
  echo "wrote favicon.svg to $(cd "$keycloak/$theme/resources/img" && pwd)"
done
