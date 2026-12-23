# Proposal

## Why

The dashboard's ledger look draws too many lines and spaces them unevenly. Most sections end with a thin line about 28px above the heavy line that opens the next one, tables start with three lines within about 70px, and closed form sections are the heaviest part of a form. The CSS uses about 40 different vertical spacing values, so rows of the same kind differ in height from section to section.

## What Changes

- Every boundary gets one line. A heavy line opens a section, and space closes it: the last row of a list or table has no line under it.
- A section heading has no line under it when a table's column names follow, because those have their own.
- Lists with bars, such as Traffic Sources and Top Countries, have no lines between their rows.
- Closed form sections are divided by thin lines. An open one starts with a heavy line, like any other section.
- Key figures in two columns on phones have lines only between them, and none that stop short.
- Vertical spacing uses one scale of eight steps, and rows of the same kind share one height.
- This covers every page of the dashboard app, including dialogs, menus and the pages outside the app shell. The landing page and the admin panel do not change.

Layout, order, columns, text, type sizes, colours and controls stay as they are. The 16px above the figure tabs (pull request #37) stays too.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `dashboard-page-style`: sections are closed by space instead of a line, each boundary has one line, bar lists have no lines between rows, and rows and gaps of the same kind are the same size on every page.

## Impact

- CSS in `ui/dashboard/src`: mostly the shared classes in `DesignSystem.css`, then the stylesheets of each page.
- `ui/DESIGN.md`: the dashboard rules gain the spacing scale, the kinds of lines and the row heights.
- Little or no change to components. No API, data or dependency changes.
