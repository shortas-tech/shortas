# Design

## Context

See proposal.md (Why) for the motivation. Today's controls are styled in four places: `.rp-route-card-check` in `RoutesPage.css`, `.rf-checkbox-label` in `RouteForm.css`, `.cv-check` in `Conversions.css`, and an inline `<style>` string in `InitializationWizard.tsx`. `DesignSystem.css` also has a `.checkbox-label` rule that nothing uses. Theme colours live in `DesignSystem.css` as tokens (`--color-primary`, `--theme-border-secondary`, `--theme-bg-secondary`, `--theme-border-focus`, ...), and `[data-theme="dark"]` overrides them.

The route card is clickable as a whole (`onClick={() => onOpen(route)}`). Its checkbox stops propagation, so only the 16px box selects. In the Grid layout the checkbox sits in the `check` column of a four-column grid (`auto 38px minmax(0, 1fr) auto`).

Tests find the card checkboxes with `getByRole('checkbox', { name: 'Select <link>' })`. No test queries the route form or conversion setting checkboxes by role.

## Goals / Non-Goals

**Goals:**
- One set of CSS classes for checkbox, radio and switch, built only from theme tokens, so dark mode needs no extra rules.
- Keep native `<input>` elements, so labels, keyboard handling, form semantics and the existing tests keep working.
- Touch-only sizing, without making desktop forms look spaced out.

**Non-Goals:**
- A React component library or wrapper components. These are CSS classes on plain markup.
- Restyling Bootstrap `.form-check` markup. The dashboard does not use it.
- Select all, indeterminate states and long-press selection.

## Decisions

### Custom-drawn native inputs (`appearance: none`)
Add classes `.check` and `.radio` to the `<input>` itself, set `appearance: none`, and draw the box with border, background and a CSS mask or `::before` for the tick and dot. The visible box is 18px.
- *Alternative:* keep `accent-color` only. Rejected: it changes only the fill colour, and the unchecked box stays the browser's own (white in dark mode on some engines).
- *Alternative:* visually hidden input with a sibling `<span>` drawn as the box. Rejected: it needs extra markup at every call site, and `appearance: none` is supported by every browser in our browserslist.

States use `:checked`, `:disabled` and `:focus-visible` (ring in `--theme-border-focus`). The checked fill is `--color-primary`, with the tick in `--theme-text-inverse`.

### Switch = checkbox with `role="switch"` and class `.switch`
`<input type="checkbox" role="switch" class="switch">`: a 36x20 track with a 16px thumb that slides on `:checked`, and a short transition that is turned off under `prefers-reduced-motion`.
- *Alternative:* a `<button aria-pressed>`. Rejected: it loses native form behaviour and label clicks, and needs JS for Space handling.
- Consequence: these four inputs now have the ARIA role `switch`, not `checkbox`. Any future test must query them with `getByRole('switch', ...)`.

### Rows via a label wrapper: `.choice-row` and `.switch-row`
- `.choice-row`: `<label class="choice-row"><input class="check">Text</label>`, a flex row with a gap. It is used by the RoutePicker, the wizard and the conversion radios.
- `.switch-row`: `<label class="switch-row"><span class="switch-row-text">Label<small>helper</small></span><input class="switch" role="switch"></label>`, with `justify-content: space-between` and full width. The route form's helper text for conversion opt-out moves inside the row.
- The wizard keeps its `id` / `htmlFor` pairing, and only its classes change.

### Touch sizing under `@media (pointer: coarse)`
Inside this query, `.choice-row` and `.switch-row` get `min-height: 44px` and vertical padding. The RoutePicker list (`.cv-routes`) keeps its 240px max-height and scrolls.
- *Alternative:* sizing by viewport width (`max-width: 900px`). Rejected: a narrow desktop window doesn't need big targets, and a tablet in landscape does.

### Card hit area: wrap the checkbox in a label
In `RoutesList.tsx`, wrap the card checkbox in `<label class="rp-route-card-select" onClick={e => e.stopPropagation()}>`. Under `pointer: coarse` the label is at least 44x44px, centred on the box, with negative margin so the card's visual padding doesn't grow. Clicking the label toggles the input natively, and stopping propagation on the label keeps the card from opening. The input keeps its `aria-label`, so the tests' `Select <link>` queries still match.
- *Alternative:* a transparent `::before` on the input to extend its hit area. Rejected: pseudo-elements on replaced/`appearance: none` inputs are unreliable across engines, and the extra area could overlap the favicon.
- In the Grid layout, the `check` column is `auto`, so it grows with the label. Negative margins limit the visual change, and the scenario forbids covering the link or the actions button.

### Cleanup
Delete `.rf-checkbox-label input`, the input rules under `.cv-check`, the wizard's `.checkbox-group` CSS and `.checkbox-label`. `.rf-checkbox-group` becomes a vertical stack of `.switch-row`s.

## Risks / Trade-offs

- [Switch role changes what assistive tech and tests see] → intended. Note it in the tasks so tests written later use `role="switch"`.
- [`pointer: coarse` misses hybrid devices whose primary pointer is fine, such as laptops with touch screens] → acceptable. Desktop sizes still work by touch, just with less margin. `any-pointer: coarse` can be added later if users report problems.
- [Negative margins on the card label could clip the card's focus outline or overlap the favicon at 360px] → check List and Grid at 360px on a touch emulator during implementation.
- [A custom-drawn tick may look slightly different across browsers] → draw it with a mask or border trick, not a font glyph, and check it in Chrome, Firefox and Safari/iOS.

## Migration Plan

CSS and markup only, with no data or API changes. It ships with the dashboard build. To roll back, revert the commit.
