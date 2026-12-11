# Tasks

## 1. Device-type classification

- [x] 1.1 Add a device-type module in `ui/dashboard/src/utils/` that returns desktop, mobile, tablet, bot or unknown from `{ os, browser?, device?, isBot? }`, following the ordered rule in design.md. Verify with a unit test table covering every scenario of the "Clicks are classified by device type" requirement: bot flag wins, Spider, iPhone, Android with Chrome Mobile, iPad, Android with Chrome, Android with no browser, Windows/Mac/Linux/Chrome OS, Other/_unknown/empty, and names in a different case.
- [x] 1.2 Add a helper that groups device-stats rows by device type (summing clicks, most clicks first, as `clickStats.ts` does for browsers). Verify with a unit test showing iPhone/iOS and Pixel/Android rows summed into one mobile entry and Mac into desktop.

## 2. Icons

- [x] 2.1 Add an icon module with inline monochrome (`currentColor`) SVG marks for Chrome, Safari, Firefox, Edge, Opera, Samsung Internet, Apple, Windows, Android, Linux and Chrome OS, a family-name lookup for browsers and for operating systems with the variant names from design.md, generic fallbacks (`Globe`, `Monitor`), and device-type icons (`Monitor`, `Smartphone`, `Tablet`, `Bot`, `HelpCircle`). Verify with a unit test that "Mobile Safari" and "Safari" resolve to the same icon, "Chrome Mobile iOS" resolves to Chrome, "Instagram" resolves to the generic browser icon, and every rendered icon is `aria-hidden` and makes no request to another origin (no `<img>` or external `href`).

## 3. Clickstream page

- [x] 3.1 In `ClickstreamUnified.tsx`, map each event to its device type with the module from 1.1 (passing `isBot`, `osFamily`, `userAgentFamily`, `deviceFamily`), and render the Device cell as type icon + label, with the device model as a secondary line unless it is Other, _unknown, empty or Spider. Remove the old `getDeviceIcon`. Verify with a component test that an iPhone click shows "Mobile" and "iPhone", and a Windows click with device "Other" shows "Desktop" and no secondary line.
- [x] 3.2 Render the Browser / OS cell with the browser icon before the browser name and the OS icon before the OS name and version. Verify with a component test that a Chrome Mobile / Android 14 click shows both names with their icons, and an Instagram click shows the generic browser icon.
- [x] 3.3 Make the device filter match on device type and add the Bot option. Verify with a component test that choosing Mobile lists only mobile clicks and choosing Bot lists only bot clicks.

## 4. Dashboard Devices chart

- [x] 4.1 In `DashboardUnified.tsx`, build `clicks_by_device` with the grouping helper from 1.2, with slices labelled Desktop, Mobile, Tablet, Bot or Unknown, and update the mock `clicks_by_device` data in `config/development.ts` to match. Verify with a component test that device-stats rows render as Mobile, Desktop, Tablet, Bot and Unknown legend entries, and in the browser check of 5.1.
- [x] 4.2 Let `PieLegend` take an optional icon per item and pass the device-type icon for the Devices chart only. Verify with a component test that the Devices legend shows the tablet icon next to "Tablet" and that the Browsers legend (like Traffic Type, which shares its code path) shows no icons.

## 5. Integration check

- [x] 5.1 Run the dashboard's full test suite, type check and build (`npm test`, `npm run build` in `ui/dashboard`), then load the Clickstream and Dashboard pages against seeded data (`infra/custom/seed-dashboard-data.py`) in light and dark themes and at a 375px viewport. Verify that icons follow the theme colour, the Device filter options all return rows, and the table stays usable on mobile. (Done with real clicks sent through the local redirect service; Chrome cannot go below 500px, so the mobile check ran at 500px.)

## Workflow follow-up

- Archive the change after review, which syncs `visitor-devices` into `openspec/specs/`.
