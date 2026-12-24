# Proposal

## Why

Two dashboard tables are harder to read than they need to be: the Clickstream shows country codes, often after "Unknown" in place of a city, and Top Performing Routes splits one address over two columns. The QR designer has two defects: its preview jumps while the size is changed, and it stays blank when a route with a saved logo is opened again.

## What Changes

- The Clickstream shows a click's place as "Germany, Berlin", or "Germany" when the city is not known. Search finds a country by its name and by its code.
- Every country has a name wherever the dashboard shows one. Singapore, Hong Kong, Taiwan, Cyprus and others were shown as codes, and Bahrain as "Bhutan".
- Top Performing Routes shows each route as one address, `go.acme.com/spring-sale`, instead of a Domain and a Route column.
- The QR preview keeps its size and position while the size is changed. The size applies to the downloaded and the saved file.
- A saved logo shows when the QR designer is opened again. A logo that cannot be loaded is reported, and the code is still drawn.
- Saving a QR code whose upload was refused reports an error. Today it reports success and stores a link to a file that does not exist.
- Logos can be PNG, JPG, GIF, WebP or SVG. Other types are refused when chosen. Until now only PNG uploads could be accepted by the storage.
- A replaced logo shows at once instead of an older cached one.

Not included: logo uploads on AWS, where the bucket's CORS rules do not allow uploads from the browser; redrawing QR codes that are already saved; and a country filter in the Clickstream.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `click-analytics-views`: how the Clickstream shows and searches a click's place, country names, and routes as one address in Top Performing Routes.
- `routes-page`: the QR designer's preview, output size, saved logo and failed saves.

## Impact

- **Dashboard** (`ui/dashboard`): `ClickstreamUnified`, `TopRoutes`, `QRCodeDesigner`, `utils/countries`, a new `utils/qrImage`, the QR calls in `services/api.ts`, their styles and tests, and the `lib` list in `tsconfig.json`. The conversions page and Top Countries get the corrected country names.
- **Unchanged**: the APIs, stored QR settings, the router, infrastructure and dependencies.
