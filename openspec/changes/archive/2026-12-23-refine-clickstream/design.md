# Design

## Context

See `proposal.md` for the reasons. The mockup `mockups/even-rhythm.html` shows the result with example data. It was made with agy, and chosen over a direction that gave the route and the destination a column each.

The API returns the route's path as `routeName` and its domain as `routeDomainName`. Both are missing when the route no longer exists, and also when looking up routes fails, so the page cannot say "Deleted route".

`.figures` is shared with conversion analytics, and `FiguresChart` builds on it.

## Goals / Non-Goals

**Goals:**
- One source for the address, used by both the row and the search.
- Spacing from the existing `--space-*` steps only.

**Non-Goals:**
- Top Performing Routes and other places that show the domain and the path apart.
- Key figures on other pages.
- Links from an event to its route.

## Decisions

### Address helper
A small pure function in `utils/` joins the domain and the path, drops leading slashes from the path, and covers missing parts. The row and the search both use it, so what is shown is what is found. The API stays as it is.

`shortUrl` in `routeHelpers.ts` is not reused: it needs a whole `RouteDto`, adds `https://`, and falls back to `example.com`, which would show a false address here.

### Wrapping
Each path segment, with its slash, is an inline block no wider than the line, so the browser breaks between segments first. A segment longer than the line falls back to `overflow-wrap: anywhere`. No spaces or special characters are added, so copying gives the plain address.

Alternative: only `<wbr>` after each slash. Rejected: the browser still breaks at a hyphen when more fits on the line, which splits `summer-lookbook-2026`.

### Row spacing
Cells use `--space-ms` (12px) above and below, the step `ui/DESIGN.md` gives rows with details. The Type column is wide enough for New and Bot on one line, so a bot row is no taller than its content. The list grows by about 8px per row.

### Column widths only above 767px
The desktop widths go inside `@media (min-width: 768px)`. As plain rules, `.cs-table .cs-route` outranks the phone rule that resets the width, and squeezes every cell. This happened in the first mockup.

### Key figures
The left edge and the inset lines are set in `Clickstream.css`, limited to this page. On phones only the left edge changes: the lines keep meeting, as `dashboard-page-style` requires.

Alternative: change `.figures` for every page. Rejected for now, because figures that are buttons need their inner space for the pressed background.

### Bot tint
The tint extends 12px (`--space-ms`) past the row on each side, inside the page's padding of at least 16px. In the dark theme the tint is see-through, so the extension must not overlap the cells, or a darker seam shows.

## Risks / Trade-offs

- [The list is longer] → 12px is the existing step for rows with details, and the page has no inner scrolling area to outgrow.
- [Existing tests find rows by the bare path] → They change to the full address in the same task.
- [Tests cannot see spacing] → Measure row padding and the left edges in a browser at five widths.
