# Design

## Context

See `proposal.md` for the reasons. The mockup `mockups/one-line.html` shows six pages and, under "Spacing & rules", the full system. It was made with agy and compared with a version that kept only one heavy line per page.

Most lines and gaps come from a few shared classes in `DesignSystem.css`: `.ledger-section`, `.ledger-head`, `.ledger-row`, `.ledger-table`, `.figures` and `.switch-row`. Pages add their own rows (`.ci-bar-row`, `.rp-route-card`, `.dom-item`, `.cva-ranked-row`, `.wm-row` and others). Each row draws its own bottom line, which is why sections end with one.

## Goals / Non-Goals

**Goals:**
- One place for spacing steps, row heights and lines, which page stylesheets use.
- Pages that were not in the mockup follow from the same rules.

**Non-Goals:**
- Horizontal spacing, type sizes, colours and layout.
- Padding inside buttons, fields, badges and menu items. Those follow the control height.
- The landing page and the admin panel.

## Decisions

### Spacing scale
Vertical margins, paddings and row gaps use these steps. `--space-2xs` and `--space-ms` are new; the others exist.

| Token | Value | For |
|---|---|---|
| `--space-2xs` | 2px | Lines of text that belong together |
| `--space-xs` | 4px | Title to subtitle, label to field to hint |
| `--space-sm` | 8px | Compact rows, section headings, column names |
| `--space-ms` | 12px | Rows with details or actions, figures, tinted panels, form buttons |
| `--space-md` | 16px | Page header and toolbar to the next part, between fields, heavy line to figure tabs |
| `--space-lg` | 24px | Between sections on phones, end of an open form section |
| `--space-xl` | 32px | Between sections above 767px |
| `--space-2xl` | 48px | Pages outside the app shell |

Alternative: keep each value and only remove lines. Rejected, because the uneven rows would show more without the lines.

### Lines
| Kind | Style | Use |
|---|---|---|
| Opener | `2px solid var(--rule-ink)` | Top of a section, the figures, an open form section, a dialog |
| Header | `1px solid var(--border-secondary)` | Under column names and view tabs; above form buttons that stay in view |
| Row | `1px solid var(--border-primary)` | Between rows; under a section heading when no column names follow; between closed form sections |
| Mark | 3px, in its state's colour | The chosen tab, tinted panels, the current sidebar item |

### Lines between rows, not under them
Rows draw their line on top, and only when another row comes before (`row + row`). The last row then needs no exception, and nothing depends on whether something follows the list. For tables the line goes on the cells of `tr + tr`.

Alternative: keep bottom lines and remove them with `:last-child`. Rejected: it fails when a list is followed by a hidden element, or split into groups.

### Heading above a table
`.ledger-head` keeps its line by default. It is dropped with `:has()` when the section's content starts with a table that shows its column names, and comes back where the names are hidden on phones. The dashboard already uses `:has()`, so no component needs a new prop.

### View tabs
The tabs of a conversion have a header line, except when a section follows directly, because it opens with its own.

### Figure grids
Each figure draws its top and left line, and the grid clips the outer ones, so lines run only between figures whatever their number. The figures beside the chart now do this too. A last odd figure spans the row in two columns.

Beside the chart, the first figure is as tall as the tabs, so the lines under both meet. Values have the tabs' size, text has one left edge, also in Needs Attention, and that panel ends where the chart does. The offer to create a first conversion takes the place of the first figure, with the same height and left edge. With only one or two items and no conversions, Needs Attention keeps its own height, because stretching it would leave a mostly empty panel.

Below 1301px these figures share one row across the full width.

The line under the tabs reaches the line beside them, and the amber edge of Needs Attention covers that line instead of standing next to it.

Alternative: a 1px gap over a coloured background, as in the mockup. Rejected, because the Needs Attention panel in the same grid is see-through in the dark theme, and an empty cell would show as a coloured block.

### Row heights
These are minimum heights: rows with more lines grow.

| Token | Value | For |
|---|---|---|
| `--row-bar` | 32px | Bar lists |
| `--row-compact` | 36px | Tables and lists with one line per row |
| `--row-head` | 44px | Section headings without column names, closed form sections, switches |
| `--row-detail` | 52px | Rows with details or buttons: routes, domains, workspaces, conversions, plan features |

On touch screens, anything that can be tapped keeps the 40px control height.

### Order of work
Shared classes first, then page by page. Each page is checked when its own stylesheet is done.

## Risks / Trade-offs

- [Shared classes change every page at once] → Compare screenshots of every page before and after, at five widths and in both themes.
- [Without a closing line, a short list beside a long one ends in empty space] → The gap before the next section stays 32px, and the heavy line still marks it.
- [Rows without lines are harder to follow] → Only bar lists lose them, and the hover background stays.
- [Tests cannot see spacing] → Verify by measuring gaps and row heights in a browser, and record the results in the tasks.
