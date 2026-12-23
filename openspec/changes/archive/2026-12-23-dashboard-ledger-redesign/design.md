# Design

## Context

See proposal.md for motivation. The dashboard is a React 18 app built with Create React App and plain CSS. `DesignSystem.css` (5,729 lines) holds the tokens for both themes and the shared classes. It has grown page by page, so it holds repeated and overriding rules, and Bootstrap's stylesheet is loaded underneath. Four pages keep more CSS in `<style>` strings inside their components (`DashboardUnified`, `Domains`, `AiAssistants`, `SettingsUnified`).

Component tests check text, roles and a few class names. jsdom applies no layout or media queries, so layout has to be checked in a browser. `sectionRow.test.ts` reads `DesignSystem.css` as text.

The mockups in `mockups/` are single HTML files with their own scripts. They settle the look, not the code.

## Goals / Non-Goals

**Goals:**
- Match the mockups in layout, type and rhythm at 360px, 768px, 901px and 1440px, in both themes.
- End with less CSS than today, with one set of shared ledger classes used by every page.
- Keep every address, API call, permission rule, plan limit and message.

**Non-Goals:**
- Pixel equality with the mockups.
- Removing Bootstrap, moving off Create React App, or sharing styles with the landing page.
- Splitting up large components beyond what the new markup needs.

## Decisions

### One branch, page by page, without a switch
The shared styles are added next to the old ones, each page moves over, and the old card styles are deleted at the end. Every step leaves a working dashboard with some pages still in the old look, so the branch can be reviewed as it grows, but it is released once. Alternative: a setting that switches between both looks. It would double the styles and the tests for a change nobody needs to turn off at run time.

### Shared ledger classes under their own names
New classes in `DesignSystem.css` cover the page header, section head, figures, ruled table and rows, status label, tabs, option buttons and the actions menu. They get new names instead of changing what `.card`, `.chart-card` and `.stats-card` mean, because Bootstrap also styles `.card` and pages not yet moved still use them. Once nothing uses the old classes, they are deleted. Page files keep only what one page needs, and the `<style>` strings move into CSS files.

### Tokens: extend, don't rename
Added are the section rule colour, darker text versions of the status colours for the light theme and lighter ones for the dark theme, and a small corner radius. Existing names stay. The landing page's values are matched where the role is the same, but its names are not copied, because the same name can hold different values on the two surfaces.

### The switchable chart is one shared component
Dashboard and route analytics use one component that takes the period's totals and daily values, and holds which figure is selected. The figures are buttons with `aria-pressed` in a labelled group. They are not tabs, because the chart below stays the same region and only its data changes. The selected figure has a heavier rule and a "Shown in chart" text for screen readers. The daily response already holds total, unique, bot and human clicks and unique IPs, so the pages keep those instead of only the total.

The selection lives in the page's state, not in the URL or on the device. Everyone starts with Clicks, and a period change or a move between compared routes keeps the selection. Alternative: put it in the URL, which adds history entries for a small view option.

Daily visitors add up to more than the period's visitors, because someone who returns the next day counts on both days. The chart says so whenever Visitors is selected.

### Tables that become rows
Lists of records are real tables on wide screens. On phones the same markup is laid out as stacked rows with CSS grid, and labels come from the cells. Changing a table's `display` removes its table meaning for some screen readers, so those tables carry explicit `role` attributes. Alternative: render two versions and hide one, which doubles the markup and the text that tests find. Route entries stay a list, as today, because a whole entry opens a route and the Grid layout shares the markup.

### Clickstream events are two-line rows
Eleven columns cannot fit 1440px beside the sidebar. Related values share a cell: route with destination, place with IP address, device with browser and system. The box with its own scrollbar goes, and the page scrolls. The number of events loaded does not change.

### Route form keeps native open and close
The sections stay `<details>` elements, so they work without script. Their summaries get the current value as text. On submit, a section that holds an invalid field is opened before the field gets focus, because the browser cannot focus a field in a closed section. The save bar sticks to the bottom of the viewport only when the form is longer than the screen.

### Pages outside the shell share one frame
Setup, invitation, logged out, suspended and sign-in error use one small layout component with the logo, a rule and a column. Today each has its own CSS. The Keycloak theme for sign-in is separate and stays.

### The top of the Dashboard and route analytics follows Lens
The chosen figure and its chart have to touch, or it is not clear that one controls the other. So the five figures with daily values are one row of tabs on the chart, and the figures without them, with Needs Attention, go beside it. At 1300px and below that column does not fit and follows the chart. Route analytics has only Conversions besides the tabs, so it goes at the end of the row instead of in a column.

### The heatmap is one Tab stop
Its 168 hours are buttons in a grid. As separate Tab stops they would block the way to the rest of the page, so Tab reaches one and the arrow keys move between them.

## Risks / Trade-offs

- [Every page changes at once] → Pages move one at a time with their tests, and each task group ends in a working app. Screenshots of every page at 360px and 1440px are compared with the mockups and with the pages before the change.
- [Old rules in `DesignSystem.css` override new ones] → New names, one place for the ledger classes, and a search for uses before each deletion.
- [Rarely seen states keep the old look: locked by plan, read-only workspace, blocked route, empty lists, failed loads] → The tasks name these states per page, and the mockups do not have to show them all.
- [Dark theme regressions] → Contrast is checked in both themes on every page.
- [Existing users have to find things again] → Pages, addresses, order of navigation and names of actions stay. Archive and Delete move into menus.
- [`cognito-sign-in` changes the account link in Settings] → Whichever merges second keeps the other's behaviour. The Security section is restyled without changing its link logic.

## Migration Plan

Deploy the dashboard container as usual. No data, settings or addresses change. To roll back, deploy the previous image.
