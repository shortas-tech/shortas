# Tasks

"Checked in a browser" means example data at 1440, 1024, 768, 767 and 360px in both themes: no sideways scrolling, clipped text or console errors.

## 1. Route address

- [x] 1.1 Add the address helper in `ui/dashboard/src/utils/` with unit tests. Verify that they cover both parts, a leading slash, no domain, no path, and neither.
- [x] 1.2 Show the address in each event row, with a quieter domain, wrapping by segment and "Unknown route". Update the tests in `ClickstreamDevices.test.tsx` that find rows by the bare path. Verify that they pass, with new cases for the full address and an unknown route.
- [x] 1.3 Search by the shown address. Verify with tests for `go.acme.com/spring`, for each part alone and for a different letter case.

## 2. Spacing

- [x] 2.1 Give event rows 12px above and below, keep the Type labels on one line, and limit column widths to 768px and wider. Verify by measuring in a browser that the space above and below differs by at most 1px on every row, including wrapped and bot rows.
- [x] 2.2 Align the first key figure with the page's left edge and inset the lines between figures above 767px. Verify in a browser that the figures, heading and rows share one left edge, and that conversion analytics looks the same as before.
- [x] 2.3 Extend the tint of bot rows by 12px on each side. Verify in both themes that no seam shows and that text on the tint has a contrast of at least 4.5:1.

## 3. Whole-page check

- [x] 3.1 Compare the page with `mockups/even-rhythm.html`, checked in a browser. Verify also that copying a wrapped address gives it without spaces.
- [x] 3.2 Run the dashboard tests, the type check and the production build. Verify that all pass with no new warnings.
