# Proposal

## Why

The Clickstream page shows each visitor's browser and operating system as plain text, which is slow to scan in a live feed. Its Device column is also broken. It expects a device type (desktop, mobile, tablet) but receives the device model name the user-agent parser reports ("iPhone", "Mac", "Other"). So every row shows the desktop icon, and the Desktop, Mobile and Tablet filters match no clicks. The Dashboard's Devices chart has the same problem: it is labelled "By device type" but its slices are model names.

## What Changes

- The dashboard classifies each click as **desktop, mobile, tablet or bot** from the fields already recorded (operating system, browser, device model, bot flag). Anything it cannot classify is **unknown**.
- Clickstream Device column: shows an icon and label for the device type, with the device model as a secondary line when the parser reports one.
- Clickstream Browser / OS column: puts a recognisable icon in front of the browser name and in front of the operating system name. Browsers and systems outside the curated set get a generic icon.
- Clickstream device filter: the Desktop, Mobile and Tablet options now match clicks of that device type, and a **Bot** option is added.
- Dashboard Devices chart: slices and legend group clicks by device type, each legend entry has its device-type icon, and it no longer splits by model and operating system.
- Icons are a small set of inline SVGs that ship with the dashboard. They load nothing from third parties.

## Capabilities

### New Capabilities
- `visitor-devices`: How the dashboard turns a click's recorded user-agent data into a device type, and how it shows a visitor's device type, browser and operating system (icons, labels, fallbacks) on the Clickstream page and in the Dashboard's Devices chart, including filtering clicks by device type.

### Modified Capabilities
<!-- None: no existing spec covers the Clickstream table columns or the Devices chart. -->

## Impact

- `ui/dashboard/src/components/ClickstreamUnified.tsx`: Device and Browser / OS cells, device filter options and matching.
- `ui/dashboard/src/components/DashboardUnified.tsx`: `clicks_by_device` is built by device type, and the Devices legend shows icons.
- New dashboard modules for device-type classification and for the browser, OS and device-type icons, with unit tests. These likely sit next to `utils/clickStats.ts`.
- `ui/dashboard/src/config/development.ts`: the mock `clicks_by_device` data uses device types.
- No backend, API, ClickHouse or dependency changes. Nothing new is recorded.
- Out of scope: the MCP `top_devices` field (still model names), recording the raw User-Agent string, telling iPads that report themselves as Macs apart from Macs, and icons for in-app browsers (Facebook, Instagram, and so on).
