# Design

## Context

See proposal.md for motivation. What shapes the approach:

- **Blank preview.** `qr-code-styling` 1.9.2 loads a logo twice, first with an `<img>` and then with an XHR, and handles no error in either. The `<img>` request carries no `Origin`, so the storage answers without CORS headers and without `Vary: Origin`. The browser caches that answer and gives it to the XHR, which CORS then blocks. The library waits forever and draws nothing. This was reproduced in Chromium with the local storage. A 404 has the same result. `getRawData` waits for the same drawing, so Save and Download hang too.
- **Wrong logo address.** The dashboard builds the address from a `key` in the upload response, which the API does not send, so it saves `/route-images/undefined`. Found while testing against the local stack.
- **Wrong logo type.** The API reads the logo's type from `?extension=` and signs the upload for it. The dashboard sends a content type in the body instead, so every logo is signed as PNG and other types are refused.
- **Jumping preview.** The library rounds each module down to whole pixels, so the code fills between 91% and 100% of the image depending on the size. The CSS also lets sizes below the box shrink the preview.
- **Same logo key.** A logo is stored as `qr-logo.{extension}`, so a replacement of the same type keeps its URL.
- **Country names feed the map.** `clicksByCountry` turns codes into display names, and the world map looks its shapes up by those names. Changing an existing name can uncolour a country.
- Only SVG is downloaded and saved, and the library's SVG has a `viewBox`.

## Goals / Non-Goals

**Goals:**
- Fix the designer in the dashboard alone, so that logos already saved and already cached work too.
- One helper each for a click's place, a country name and a route address.

**Non-Goals:**
- Replacing or patching `qr-code-styling`.
- Changing storage CORS, keys or API contracts.
- Adding a wider quiet zone around the code.

## Decisions

### The designer loads the saved logo itself
It fetches the saved URL with `cache: 'reload'`, checks the status, checks that the image decodes, and gives the library a `blob:` URL. The library then only sees images that are known to load. The saved URL and the displayed URL are separate state: saving without a new logo stores the saved URL, never the `blob:` one. A response that arrives after the route changed or the designer closed is ignored. Object URLs are revoked when replaced and on unmount.

A chosen file goes through the same decode check before it replaces the current logo.

*Alternatives:* `crossOrigin: 'anonymous'` on the library fixed a fresh URL in the test, but can still receive a copy cached without CORS headers, and does not cover a 404. Adding `Vary: Origin` in nginx needs a change in every environment and leaves the 404 case. A query parameter alone does not fix logos already saved.

### Save waits for a usable state
Save and Download are unavailable while settings and the logo load, so defaults cannot overwrite saved settings. If the saved logo fails to load, Save stays unavailable until it is replaced or removed; Download gives what the preview shows.

### The logo's address comes from the upload URL
The stored address is the presigned upload URL without its signature, plus `?v=<timestamp>`. It is right for every storage address style, needs no image base URL in the designer and no API change. The key is unchanged, so no old files pile up, and the API stores the address as an opaque string.

*Alternatives:* adding `key` to the API's response changes a contract the dashboard can do without. A new key for each upload needs an API change and cleanup.

### Only logo types the API can sign
The designer sends the extension the API expects and accepts exactly the types it knows: PNG, JPG, GIF, WebP and SVG.

### Check upload responses
Both `PUT`s go through one helper that throws unless `response.ok`. The existing `catch` then shows the error, and settings are written last. If the logo is stored but the QR image is refused, the logo file has already been replaced; a second save corrects it.

### Draw once at a fixed size, set the size on export
The library always draws at 1024 × 1024, and the preview's SVG fills its box by CSS. Size is no longer part of the drawing options, so moving the slider does not redraw. Download and Save share one export function that takes the library's SVG and sets `width` and `height` on its root, keeping the `viewBox`. Download then saves that file itself instead of calling the library's `download`. At 1024 rounding costs little margin, and the result matches the preview by construction. The logo margin, 4px at the default 280px, is scaled to the drawing size.

*Alternatives:* two library instances would keep the rounding difference between preview and file. Turning rounding off can leave hairline gaps between modules.

### Country names: our table first, then the browser
`getCountryDisplayName` keeps its table and asks `Intl.DisplayNames` (English) only for codes that are missing from it. Names the map relies on therefore do not change. `bh` is corrected in both the name and the map table. "Hong Kong" and "Macao" are added to the table, because the browser's names carry a suffix. `ZZ`, which the browser calls "Unknown Region", stays a code. `es2020.intl` is added to `lib` in `tsconfig.json` for the types. Where the API is missing, the code is shown, as today.

*Alternatives:* using the browser for all names gives "Congo - Kinshasa" or "Myanmar (Burma)", which the map does not know. Typing in the missing names by hand is how the table came to be incomplete.

### One address component
The Clickstream's local `Address` component moves to its own file, and Top Performing Routes uses it inside the row's link. Its styles move with it. Wrapping after a slash and "Unknown route" then work the same in both.

## Risks / Trade-offs

- [Logos saved before this change have an address that leads nowhere] → The designer says the logo could not be loaded, and the member adds it once more. The saved QR image itself contains the logo and is not affected.
- [Codes saved earlier keep their old drawing until saved again] → They still scan. Nothing is redrawn without the member.
- [A new saved file differs slightly from one saved before at the same size, in margin] → Intended; it now matches the preview.
- [Newly named countries may not match the map's names, such as Falkland Islands] → Test that every name the browser adds either finds its shape or has none on this map.
- [`cache: 'reload'` downloads the logo on every opening] → One small file, on a page that is opened rarely.
