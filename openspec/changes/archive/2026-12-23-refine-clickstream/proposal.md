# Proposal

## Why

The Clickstream shows a route's path before its domain, as two separate values, so a member cannot read or copy the address that was clicked. Its spacing is also uneven: text sits 8px below one line and 8 to 15px above the next, the key figures start 14px to the right of everything else, and the tint of bot rows touches their text.

## What Changes

- Each event shows its route as one address, `{domain}/{path}`, with the domain quieter than the path. Long addresses wrap after a slash.
- A route that is no longer known shows "Unknown route" instead of two dashes.
- Search finds the address as it is shown. Today `go.acme.com/spring` finds nothing, because the domain and the path are searched apart.
- Event rows have 12px above and below their content. New or Returning and Bot share one line.
- The first key figure starts at the page's left edge. On wide screens the lines between figures no longer touch the heavy line above them.
- The tint of bot rows reaches past their text on both sides, and the text stays in its column.

The columns, their order, the fields, the filters and the live updates stay as they are. Other pages do not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `click-analytics-views`: the Clickstream shows a route as one address, finds it by that address, and spaces its rows and figures evenly.

## Impact

- `ui/dashboard/src/components/ClickstreamUnified.tsx`, `Clickstream.css` and `ClickstreamDevices.test.tsx`, plus a small address helper with its test.
- No API, data or dependency changes: the API already sends the domain and the path.
