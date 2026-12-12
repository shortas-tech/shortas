# Tasks

## 1. Shared control styles

- [x] 1.1 Add `.check`, `.radio` and `.switch` input styles to `DesignSystem.css` (`appearance: none`, 18px box, 36x20 switch track, checked/disabled/`:focus-visible` states from theme tokens, transition off under `prefers-reduced-motion`); verify by rendering one of each in light and dark theme in the running dashboard, with no white native box in dark mode
- [x] 1.2 Add `.choice-row` and `.switch-row` layout classes, with `min-height: 44px` under `@media (pointer: coarse)`; verify in browser devtools touch emulation that a row measures at least 44px tall, and that it does not with a mouse pointer
- [x] 1.3 Remove the unused `.checkbox-label` rule from `DesignSystem.css`; verify with `grep -rn "checkbox-label" ui/dashboard/src` that no usage remains

## 2. Settings become switches

- [x] 2.1 Convert the route form Options (Enable OpenGraph, Allow Debug, Exclude from conversion tracking) to `.switch-row` labels with `role="switch"` inputs, move the opt-out helper text inside its row, make `.rf-checkbox-group` a vertical stack, and delete the old `.rf-checkbox-label input` rule; add a test that finds each option with `getByRole('switch', { name })`, toggles it, and checks that the disabled opt-out switch cannot be turned on without a workspace
- [x] 2.2 Convert the conversion editor's "Accept values only from servers" to a `.switch-row` switch; add a test that finds it with `getByRole('switch')` and that toggling it updates `serverValuesOnly` in the saved payload
- [x] 2.3 Check the route form at 360px width: each switch sits at the end of its own row with no horizontal overflow (manual check in devtools)

## 3. Checkboxes and radios use the shared look

- [x] 3.1 Switch the conversion RoutePicker rows and the All routes / Chosen routes radios to `.choice-row` with `.check` / `.radio`, and remove the input rules under `.cv-check` in `Conversions.css`; verify the existing conversion editor tests still pass, and in touch emulation that each picker row is at least 44px tall and toggles when tapped anywhere on the row
- [x] 3.2 Switch the initialization wizard's skip-domain checkbox to `.choice-row` / `.check`, keeping its `id`/`htmlFor`, and delete the `.checkbox-group` CSS from the wizard's inline styles; verify that clicking the label text still toggles it and disables the domain input

## 4. Route card hit area

- [x] 4.1 In `RoutesList.tsx`, wrap the card checkbox in `<label className="rp-route-card-select">` that stops click propagation, keeping the input's `aria-label`; update `RoutesPage.css` so the label is at least 44x44px under `pointer: coarse`, with negative margins to keep card spacing; verify that the existing `Select <link>` tests in `RoutesList.test.tsx` and `RoutesPage.test.tsx` still pass
- [x] 4.2 Add a test that clicking the `.rp-route-card-select` label (not the input) selects the route, leaves the URL at `/routes`, and a second click deselects it; and that clicking the card body still opens the route
- [x] 4.3 Check List and Grid layouts at 360px in touch emulation: the selection area is at least 44x44px, does not cover the link or actions menu button, and a near-miss tap beside the box selects without opening (manual check)

## 5. Integration

- [x] 5.1 Run `npm test -- --watchAll=false` and `npm run build` in `ui/dashboard`; both succeed
- [ ] 5.2 Check every changed control in light and dark theme, in Chrome, Firefox and Safari/iOS (or iOS simulator): tick and dot are drawn correctly and the focus ring is visible with keyboard navigation

## Workflow follow-up

- Archive the change once implemented and reviewed, syncing the `dashboard-form-controls` and `routes-page` spec deltas.
