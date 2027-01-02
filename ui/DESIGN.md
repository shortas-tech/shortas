# Shortas UI design brief

Read this before designing or changing any Shortas UI. It is written for people
and for AI design tools that start without other context. The CSS files named
below are the source of truth: if a value here differs, the CSS wins, and this
file needs fixing.

## Product

Shortas makes short links on a customer's own domain and shows the clicks,
conversions and revenue behind each one. It is for marketing teams and small
agencies, not developers.

The character is crisp, calm and businesslike: light surfaces, dark ink,
real-looking data as the main visual. Two colours carry the product's meaning:
petrol for clicks and lime for the revenue they bring. Everything else is ink.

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

| Role | Light | Dark |
|---|---|---|
| Ink: text, heavy rules, main button | `#0e1f24` | `#f5f7f6` |
| Text on the main button | `#ffffff` | `#0e1f24` |
| Page, or tinted panel | `#f5f7f6` | `#0e1f24` |
| Surface | `#ffffff` | `#14282e` |
| Tinted surface | `#ebf0ee` | `#1a323a` |
| Quiet text | `#455b62` | `#a9c1c8` |
| Lines, normal and strong | `#d4dfdc`, `#aabcb8` | `#253f48`, `#3a5964` |
| Clicks, and links in text | `#0e5a6d` | `#5fd0de` |
| Revenue: bars | `#82be14` | `#9ce024` |
| Revenue: lines in charts | `#6a9a10` | `#9ce024` |
| Revenue: text | `#436b05` | `#9ce024` |
| Errors | `#c42b3b` | `#ff7a88` |

- Petrol means clicks and what is counted from them: sessions, visitors, people
  and bots. It also marks links in text, focus and what is selected.
- Lime means revenue and nothing else. The landing page is the exception: it may
  also use petrol and lime as accents, see "Landing rules". Its bar shade is only 2.3:1 on white, so
  it always has its amount beside it, and text uses the darker shade.
- Conversions and any other count are drawn in ink. Only the landing page's
  example funnel colours its later steps.
- Red is for falls, bad statuses, errors and destructive actions, always with a
  word or sign. Rises and good statuses have the normal text colour. A status
  that waits has a dashed outline.
- Main buttons are ink, except two on landing. Amber `#f59e0b` is only in the logo.
- The colours a customer can choose for a QR code are theirs, not the brand's.
- Every text colour reaches 4.5:1 on every surface it is used on. Never use
  colour as the only signal.

## Type

- DM Sans for text on every surface, and for figures in columns
  (`font-variant-numeric: tabular-nums`).
- Bricolage Grotesque for headings, the wordmark and large single figures. Its
  digits differ in width, so never use it in a column.
- JetBrains Mono for links and code on landing, and for addresses and keys in the
  dashboard and admin.
- Each surface serves its own fonts. Nothing may load from a font service.
- DM Sans and Bricolage Grotesque have no Cyrillic or Greek: such names appear in
  a system font.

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

The look is a ledger: rules, rows and framed examples instead of cards.

- A section opens with `SectionHead`: a small mono label and the heading on the
  left, a one- or two-line summary on the right, and a 2px ink rule
  (`--color-rule`) below. 1px rules (`--color-border-strong`, `--color-border`)
  divide what follows.
- An example stands in a `.frame` with a `.frame-head`. The frame opens with the
  ink rule. The petrol and lime line (`--accent-line`) is only on the hero's
  example and the Pro plan: on every frame it would lose its effect.
- The pricing options are joined columns of one table, with their buttons on one
  line.
- Corners are nearly square: 2 to 4px on frames, labels and option buttons,
  `--radius-xs` on main buttons.
- Shared classes for examples: `.option` for choices, `.view-switch` for what a
  panel shows, `.example-label`, `.pro-label` and `.small-label`.
- Clicks and revenue in examples use `--figure-clicks`, `--figure-revenue` and
  `--figure-revenue-text`, other counts the text colour. The example funnel runs
  from petrol through `--accent-funnel-middle` to lime.
- Accents: petrol for icons, numbers and the hero's "bring in sales", which has a
  lime underline; lime for `.pro-label`, "Most popular" and the check marks in
  pricing; `.duet-mark`, two small bars, in the hero. Role labels are ink for
  Owner, petrol for Admin and lime for User. An accent is decoration: words say
  the same, and marks are hidden from screen readers.
- "Start free" is ink in the header and hero, like the button on the sign-up form.
  One button is petrol (`.btn-clicks`, Get Pro) and one lime (`.btn-revenue`, the
  closing "Start free").
- Lime text is `--figure-revenue-text` on light and `--color-dark-revenue` on dark
  backgrounds. Text on a lime button is ink. `src/colours.test.ts` checks the
  contrast of each pair.
- Sections alternate between white and `--color-bg-secondary`. AI assistants and
  the closing section are dark (`--color-dark-*`).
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
- `.status-label` with `good`, `wait` or `bad`: a status, always a word.
- `.ledger-tabs`, `.option-btn` and `.range-group`: views, choices and periods.
- `.field`, `.field-label`, `.field-hint` and `.field-error`: form fields.
  `.form-actions` keeps Save and Cancel in view.
- `.address`: short links, hosts and keys, the only text in a mono font.

Dialogs use the `Dialog` component and row menus use `ActionsMenu`. Both handle
the keyboard and return the focus. Delete and Archive go last in the menu, never
beside the row's main action.

Colour:

- Figures, bars and charts use only the `--figure-*` names: `--figure-clicks`,
  `--figure-revenue`, `--figure-revenue-line`, `--figure-revenue-text`,
  `--figure-count` and, for a second series of counts, `--figure-count-2`.
  Classes `.clicks` and `.revenue` colour text. Bars lie on `--bar-track`.
- Key figures are coloured, and so are columns where clicks and revenue stand
  side by side. In bar lists the bar has the colour and the number stays ink.
- Maps and the heatmap use five steps: `--clicks-1` to `--clicks-5` for clicks
  and `--count-1` to `--count-5` for conversions. More is darker in the light
  theme and lighter in the dark one.
- Links and selected items use `--ink-accent`, errors `--ink-error`.
- Text on `--fill-primary` and `--fill-error` is `--on-primary`, which is dark in
  the dark theme. Never write white there.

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
- The shared typefaces, served with the site. Diagrams are pictures, which can't
  load them, so their text falls back to a system font.
- A 2px rule opens each section. Corners are nearly square.
- Diagrams are drawn on white, 400 wide and in one column, so they can be read on
  a phone. Pictures of the dashboard are screenshots with example data.
- Do not replace Starlight's components. New styles go in `theme.css`.
- An example of the API has a panel attached below it: method, path, body, the
  ink Run button and the answer. The field for the key stands between two thin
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
