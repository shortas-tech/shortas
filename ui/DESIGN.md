# Shortas UI design brief

Read this before designing or changing any Shortas UI. It is written for people
and for AI design tools that start without other context. The CSS files named
below are the source of truth: if a value here differs, the CSS wins, and this
file needs fixing.

## Product

Shortas makes short links on a customer's own domain and shows the clicks,
conversions and revenue behind each one. It is for marketing teams and small
agencies, not developers.

The character is crisp, calm and businesslike: light surfaces, navy ink, one
cobalt accent, real-looking data as the main visual. Amber is the brand's
signature dot, so use it sparingly.

## Surfaces

| | `ui/landing` | `ui/dashboard` | `ui/admin` |
|---|---|---|---|
| For | Visitors deciding to sign up | Customers at work | Internal staff |
| Feel | Spacious, persuasive | Compact, clear | Dense, plain |
| Themes | Light only | Light and dark (`data-theme="dark"`) | Light only |
| Tokens | `src/index.css` | `src/components/DesignSystem.css` | `src/index.css` |
| Shared classes | `src/App.css` | `src/components/DesignSystem.css` | `src/index.css` |

The customer guide, `ui/docs`, is a fourth surface: see [Guide rules](#guide-rules).

Token names differ between the three, and the same name can hold a different
value (`--radius-sm` is 10px on landing and 4px in the dashboard). Use the names of the
surface you are working on, and never copy across. The exception is admin, whose
tokens and ledger classes repeat the dashboard's names and light values: change
both together.

## Shared colours

| Role | Value |
|---|---|
| Ink, main text | `#0f172a` |
| Muted text | `#64748b` |
| Borders | `#e2e8f0`, stronger `#cbd5e1` |
| Primary (cobalt) | `#2563eb`, dark `#1d4ed8` |
| Brand amber | `#f59e0b`; for amber text on white use `#b45309` |

On landing, emerald `#059669` means revenue and indigo `#4f46e5` marks the paid plans.
Emerald `#059669` (`--color-emerald`) is only 3.8:1 on white: use it for bars,
and `#047857` (`--color-emerald-text`) for text. Muted text drops below 4.5:1 on tinted
backgrounds: use `#475569` there.
Never use colour as the only signal.

## Type

- Inter for text on every surface.
- Plus Jakarta Sans for headings, on landing only.
- JetBrains Mono for links and code on landing, and for addresses and keys in the
  dashboard and admin.
- Tabular figures for metrics (`font-variant-numeric: tabular-nums`).

## Logo

A white "s" with an amber dot on a navy tile, followed by the lowercase
wordmark "shortas" ending in an amber dot. Copy the geometry from
`ui/brand/shortas-icon.svg`; never redraw it.

## Landing rules

`openspec/specs/landing-page/spec.md` decides content and section order.
`landing-pricing` and `brand-logo` in the same folder also apply. In short:

- Order: hero, conversion tracking, agencies, features, AI assistants, how it
  works, pricing, FAQ, closing call to action, footer.
- The hero is about knowing which links bring in sales. It mentions neither
  the technology nor self-hosting.
- Only the hosted service is offered: no open-source edition, no self-hosting
  and no link to the source code.
- The primary action is "Start free", visible on phones without opening the menu.
- No invented customers, logos, testimonials, usage figures, uptime or
  compliance claims. Figures in illustrations carry a visible "Example" label.
- Features that Free lacks, such as conversion tracking and AI assistants, are
  marked as part of Pro and Agency.

Layout: content is at most 1180px wide, sections have 104px vertical padding
(36px on phones).

The look is a ledger: rules and rows instead of cards.

- A 2px ink rule (`--color-rule`) opens a table, list or statement, and 1px
  rules (`--color-border-strong`, `--color-border`) divide it. Only the pricing
  options are cards.
- Corners are nearly square: 3 to 4px on labels and option buttons,
  `--radius-xs` on main buttons, `--radius-md` on the pricing cards.
- A section opens with `SectionHead`: a small mono label and the heading on the
  left, a one- or two-line summary on the right.
- Shared classes for examples: `.option` for choices, `.view-switch` for what a
  panel shows, `.example-label`, `.pro-label` and `.small-label`.
- Sections alternate between white and `--color-bg-secondary`. AI assistants is
  the only dark one (`--color-dark-*`).
- Phones start at 767px. Keep the page under 10,000px tall at 360px wide: let
  descriptions open and close there instead of stacking everything.
- Wrap example addresses in `Address`, so they never break inside a word.

## Dashboard rules

`openspec/specs/dashboard-page-style/spec.md` holds the requirements for every
page; each page also has its own spec. The look is the landing page's ledger,
more compact: rules and rows on the page's own background instead of cards.

- A page opens with `.page-header`, `.page-title` and `.page-subtitle`. Its
  sections use the `LedgerSection` component: a 2px `--rule-ink` rule, a heading
  with a short summary, and controls on the right. 1px `--border-primary` rules
  divide what is inside.
- The page is `--bg-secondary` and tinted panels are `--bg-primary`. Only what
  floats over the page, such as dialogs and menus, uses `--bg-elevated` and a
  shadow.
- Corners are nearly square: `--radius-xs` on buttons, fields and labels.
- Forms and pages of text are 820px wide (`.page-narrow`). Pages outside the app
  shell use the `PageFrame` component.

Lines and vertical spacing, the same on every page:

- One line per boundary. A 2px `--rule-ink` line opens a section, 1px
  `--border-secondary` goes under column names and view tabs, and 1px
  `--border-primary` goes between rows. A 3px coloured edge marks a panel.
- Rows draw a line above themselves, only after another row, so no list, table
  or section ends with one. Space closes a section.
- A heading has no line when column names follow it. Bar lists have no lines:
  the bars guide the eye.
- Closed sections of a form have a thin line; an open one has the heavy line.
- Vertical gaps use only `--space-2xs` to `--space-2xl` (2, 4, 8, 12, 16, 24, 32
  and 48px). Sections are 32px apart, 24px on phones. The page header and the
  toolbar are 16px from what follows.
- Rows have a least height: `--row-bar` 32px for bars, `--row-compact` 36px for
  one line of text, `--row-head` 44px for section headings and switches, and
  `--row-detail` 52px for two lines or actions.

Shared classes, all in `DesignSystem.css`:

- `.figures`: key figures, a leading row and a compact one. A figure that
  redraws the chart below it is a button with `aria-pressed`. On the Dashboard
  and route analytics these are one row of tabs (`FiguresChart`).
- `.ledger-table`: tables. With `.stacks`, each row becomes stacked lines on
  phones; give the table, rows and cells their `role`, because that layout
  removes them for screen readers.
- `.ledger-rows` and `.ledger-row`: lists whose rows hold a name, details and
  actions. Add `.compact` when each row is one line.
- `.status-label` with `good`, `wait`, `bad` or `info`: a status, always a word.
- `.ledger-tabs`, `.option-btn` and `.range-group`: views, choices and periods.
- `.field`, `.field-label`, `.field-hint` and `.field-error`: form fields.
  `.form-actions` keeps Save and Cancel in view.
- `.address`: short links, hosts and keys, the only text in a mono font.

Dialogs use the `Dialog` component and row menus use `ActionsMenu`. Both handle
the keyboard and return the focus. Delete and Archive go last in the menu, never
beside the row's main action.

Colour:

- Coloured text uses `--ink-accent`, `--ink-success`, `--ink-warning` and
  `--ink-error`. They reach 4.5:1 in both themes, which the `--color-*` values
  do not.
- White text sits on `--fill-primary` or `--fill-error`. Bars and charts use
  `--bar-fill` on `--bar-track`.
- Green and red mean a change against an earlier period, a status, an error or a
  destructive action, always with a word or sign. Revenue is not green.

Phones start at 767px. Controls take their height from `--control-height`, which
is larger on touch screens. Check both themes.

## Admin rules

`openspec/specs/admin-page-style/spec.md` holds the requirements for every page,
`admin-panel` what the pages do. The look is the dashboard's ledger, denser and
light only. "Dashboard rules" on lines, spacing and colour apply here too, with
these differences:

- A 4px `--rule-ink` bar runs across the top of the window and the logo carries an
  "Admin" label, so nobody takes the panel for the customer dashboard. Keep both.
- The page is `--bg-secondary`; the sidebar and tinted panels are `--bg-primary`.
  Only dialogs have a shadow.
- Pages open with `PageHeader`; sections use `LedgerSection`. Lists use
  `LedgerTable` with `Row` and `Cell`, which state their roles.
- A table fits its page without scrolling sideways. Below 768px its rows become
  stacked lines, each value with the `label` of its `Cell`. From 768 to 1199px a
  wide list gives `pairs`, which puts two related values in one column.
- Short links, hosts and keys go in `Address`, which wraps only between their
  parts. Flagged addresses are never links. Emails are plain text.
- Status is a `StatusLabel`: a word with a tone. Threat types go through
  `threatName`, which has the dashboard's words. The API still gets its codes.
- Messages use `Notice`. A block is shown once, in a red-edged notice at the top
  of the page, together with the button that lifts it.
- A destructive action is offered as `.btn-danger-outline`, away from the page's
  main content, and confirmed with a filled `.btn-danger` in a dialog that says
  what will happen. Decisions in the review queue are never red.
- Phones start at 767px: one top bar, and the navigation is a drawer.

## Guide rules

`ui/docs` is the customers' guide, built with Astro Starlight. It is for reading,
so it keeps Starlight's layout and components, and takes the brand through CSS
variables in `src/styles/theme.css`.

- Light and dark. Dark uses the dashboard's values.
- Inter for text and headings, JetBrains Mono for code and addresses, both served
  with the site.
- A 2px rule opens each section. Corners are nearly square.
- Diagrams are drawn on white, 400 wide and in one column, so they can be read on
  a phone. Pictures of the dashboard are screenshots with example data.
- Do not replace Starlight's components. New styles go in `theme.css`.
- An example of the API has a panel attached below it: method, path, body, the
  blue Run button and the answer. The field for the key stands between two thin
  lines before the first section. Red is only for the button that confirms a
  deletion.

## Rules for every surface

- React and plain CSS. No Tailwind, UI kits, icon fonts or new dependencies.
  Icons are inline SVG. The guide is the exception: it uses Starlight.
- Reuse existing tokens and classes before adding new ones.
- No sideways page scrolling at 360px wide.
- Text contrast meets WCAG AA. Everything works by keyboard with a visible
  `:focus-visible` style.
- Respect `prefers-reduced-motion`.
- Use semantic HTML, with headings in order and labels on controls.
- Write short, plain sentences. No hype and no exclamation marks.

## Avoid

Purple-gradient "AI" styling, glass effects on everything, emoji as icons,
stock photos, long scroll animations, and rows of identical icon cards when a
real product view would say more.
