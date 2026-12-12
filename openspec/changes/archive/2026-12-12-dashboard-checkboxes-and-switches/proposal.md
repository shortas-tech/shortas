# Proposal

## Why

The dashboard's checkboxes and radios are native browser controls, and four unrelated rules style them, or don't. The result looks different from page to page, ignores dark mode in some browsers, and is hard to use on phones: the boxes are 16px. On a route card, a tap that just misses the checkbox opens the route instead of selecting it.

## What Changes

- Add one shared look for checkboxes and radios, drawn from the theme tokens in light and dark mode, with visible focus, checked and disabled states.
- Show on/off settings as switches instead of checkboxes: Enable OpenGraph, Allow Debug and Exclude from conversion tracking in the route form, and Accept values only from servers in the conversion editor. Each switch is a full-width row with the label on the left, the switch on the right, and any helper text underneath. Its underlying control is still a checkbox, announced as a switch.
- On touch devices, make every checkbox, radio and switch row a tap target at least 44px tall, including rows in the conversion route picker.
- Give the selection checkbox on a route card a hit area of at least 44x44px on touch devices. A tap anywhere in that area selects or deselects the route and never opens it.
- Remove the per-page checkbox rules, the initialization wizard's inline checkbox styles and the unused `.checkbox-label` rule, in favour of the shared styles.
- Out of scope: a "select all" control on the route list, and long-press selection.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `dashboard-form-controls`: adds requirements for one shared checkbox and radio look, switches for on/off settings, and minimum touch target sizes.
- `routes-page`: the route card's selection checkbox gets a larger hit area on touch devices, and a tap in that area never opens the route.

## Impact

- `ui/dashboard/src/components/DesignSystem.css`: new shared checkbox, radio and switch styles; remove `.checkbox-label`.
- `ui/dashboard/src/components/RouteForm.tsx` and `RouteForm.css`: the Options group becomes switch rows.
- `ui/dashboard/src/components/conversions/ConversionEditor.tsx`, `RoutePicker.tsx` and `Conversions.css`: Trust becomes a switch; radios and the picker rows use the shared styles.
- `ui/dashboard/src/components/InitializationWizard.tsx`: the skip-domain checkbox uses the shared styles; its inline checkbox CSS is removed.
- `ui/dashboard/src/components/routes/RoutesList.tsx` and `RoutesPage.css`: a wrapper around the card checkbox provides the larger hit area.
- No API, data or dependency changes. Existing tests that tick these inputs should keep working, because the inputs stay native checkboxes and radios.
