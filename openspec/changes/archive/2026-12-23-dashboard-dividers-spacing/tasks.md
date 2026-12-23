# Tasks

"Checked in a browser" means example data at 1440, 1024, 901, 768 and 360px in both themes: no sideways scrolling, clipped text, console errors or new accessibility problems.

## 1. Shared system

- [x] 1.1 Save screenshots of every page, dialog and menu at 1440 and 360px as the baseline, and list each page's gaps between sections and row heights. Verify that the list covers every route in the app and the pages outside the app shell.
- [x] 1.2 Add `--space-2xs`, `--space-ms` and the four `--row-*` tokens to `DesignSystem.css`, with the kinds of lines and row heights described in `ui/DESIGN.md`. Verify that no page changes yet.
- [x] 1.3 Apply the lines, steps and heights of `design.md` to the shared section, heading, row, table, switch and empty-state classes, including tables stacked on phones. Verify in a browser, on the Dashboard and Settings, that no list ends with a line and that a heading above visible column names has none.
- [x] 1.4 Give the page header, toolbar, content area and section gap one set of steps. Verify by measuring that the gap between sections is 32px above 767px and 24px below on the Dashboard, route analytics, conversion analytics and Settings.

## 2. Dashboard and route analytics

- [x] 2.1 Rework the lines around the figure tabs, the chart and the figures beside it, with the grid for two columns. Keep 16px above the tabs. Verify in a browser on the Dashboard, route analytics and the comparison view, also at 1301 and 1300px.
- [x] 2.2 Remove the lines from bar lists and give them one row height; align Top Performing Routes, Top Destinations, Conversions, the heatmap and the map with the system. Verify that rows of the same kind measure the same, and that hovering a country still highlights it on the map.

## 3. Routes

- [x] 3.1 Align the route list, its grid layout, the selection bar, pagination and the comparison rail. Verify in a browser with a blocked route and a selected route, and that the 44px selection area on touch screens still works.
- [x] 3.2 Give closed sections of the route form thin lines and an open one the heavy line, and align its fields, switches, conditional rules and buttons. Verify in a browser on the create and edit forms with every section closed and open.
- [x] 3.3 Align the QR code page. Verify in a browser.

## 4. Other pages

- [x] 4.1 Align Domains with its DNS panel, and Workspaces with its members dialog. Verify in a browser with DNS instructions open and closed.
- [x] 4.2 Align Clickstream, including its stacked rows on phones. Verify in a browser.
- [x] 4.3 Align the conversion list, form, install view, event log and analytics. Verify in a browser on each view.
- [x] 4.4 Align Settings with its plan table, and AI assistants. Verify in a browser.
- [x] 4.5 Align dialogs, menus, notifications and alerts. Verify that none shows a line under its last row or two lines together.
- [x] 4.6 Align the setup, invitation, logged-out, suspended and sign-in error pages. Verify in a browser.

## 5. Whole-app check

- [x] 5.1 Search the dashboard's CSS for vertical spacing outside the scale and for `2px solid var(--rule-ink)`. Verify that what remains is an exception named in `design.md`.
- [x] 5.2 Compare every page with the baseline of 1.1. Verify that layout, text and order are unchanged, that no page is more than 5% taller, and that gaps and row heights match `design.md`.
- [x] 5.3 Run the dashboard tests, the type check, the production build and a keyboard walk through each page. Verify that all pass with no new warnings.
