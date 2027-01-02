# Design

## Context

See proposal.md for the motivation. Most colours and all fonts are already defined in one place per app: `DesignSystem.css` in the dashboard, `src/index.css` in landing and admin, `theme.css` in the guide, and the variables at the top of the three Keycloak themes. About 60 lines elsewhere write colours directly, mainly the logo, the QR colour choices, the world map, the country legend and the Settings illustration.

The look was designed in the Duet and Mirror mockups. Those are throwaway prototypes: this file holds the values that count.

## Goals / Non-Goals

**Goals:**
- Change the look by changing definitions, not pages.
- Keep both dashboard themes and every contrast rule.

**Non-Goals:**
- Renaming existing variables across the apps.
- A package of styles shared by the apps. `ui/DESIGN.md` says why each has its own.

## Decisions

### The colours

| Role | Light | Dark |
|---|---|---|
| Ink: text, heavy rules, main button | `#0E1F24` | `#F5F7F6` |
| Text on the main button | `#FFFFFF` | `#0E1F24` |
| Page | `#F5F7F6` | `#0E1F24` |
| Surface | `#FFFFFF` | `#14282E` |
| Tinted surface | `#EBF0EE` | `#1A323A` |
| Quiet text | `#455B62` | `#A9C1C8` |
| Lines, normal and strong | `#D4DFDC`, `#AABCB8` | `#253F48`, `#3A5964` |
| Clicks: text, bars, lines; links in text | `#0E5A6D` | `#5FD0DE` |
| Revenue: bars | `#82BE14` | `#9CE024` |
| Revenue: lines in charts | `#6A9A10` | `#9CE024` |
| Revenue: text | `#436B05` | `#9CE024` |
| Error text | `#C42B3B` | `#FF7A88` |

Measured against the page, surface and tinted surface, every text colour above reaches at least 4.8:1 in both themes.

Revenue needs three shades in the light theme. The lime that makes the look is only 2.3:1 on white: fine for a bar with its amount beside it, too weak for a thin line and unreadable as text. A single darker green was rejected because it loses the contrast with petrol that Duet is built on.

Admin has no dark theme and uses the light column. Landing uses it too, with the dark column for its one dark section.

### New names for the two meanings

`--figure-clicks`, `--figure-revenue`, `--figure-revenue-line` and `--figure-revenue-text` are added in each app. Charts and figures use only these. The existing names, such as `--ink-accent` and `--bar-fill`, keep working with new values. Reusing `--color-success` for revenue was rejected: a later change to statuses would recolour money.

### Waiting states

"Pending" and other states between good and bad have no colour of their own in Duet. They use normal text with a dashed outline, so amber is left only in the logo and nobody takes it for a warning.

### The world map and heatmap show clicks

Their steps of blue become steps of petrol. In the dark theme more clicks are lighter, in the light theme darker, as the heatmap already does.

### Things that keep their colours

- The logo, icons and the amber dot, until the rebrand.
- The QR designer's choices: customers' own codes use them.
- The second line in conversion charts is replaced, because orange has no meaning in Duet: conversions are drawn in ink.

### Fonts

`@fontsource-variable/dm-sans` and `@fontsource-variable/bricolage-grotesque`, added like today's fonts. Keycloak gets copies of their files, as it does of Inter now. Neither has Cyrillic or Greek, which Inter had, so such names appear in a system font. Keeping Inter only for those scripts was considered, and rejected: it adds a third typeface for a few names, and the web-fonts spec already allows it.

Bricolage Grotesque's digits are not all the same width. Large single figures use it; columns of figures use DM Sans with tabular figures.

### Order

Dashboard first, as the largest and the only one with two themes, then admin, which copies its values, then landing, the guide and Keycloak.

## Risks / Trade-offs

- [The amber-dotted navy logo does not match the new colours] → Accepted until the rebrand, which must come before the first customer.
- [DM Sans is a little wider or narrower than Inter, so text wraps differently] → Compare every page before and after at 1440px and 360px.
- [Green statuses were easy to spot] → The word stays, and bad statuses stay red, which are the ones that need attention.
- [Three Keycloak themes depend on its own class names] → Only variables and font files change, not selectors.

## Migration Plan

One pull request per task group is possible; the surfaces do not depend on each other. Keycloak caches themes, so its container is restarted on deploy. Rollback is reverting the commit. No data changes.
