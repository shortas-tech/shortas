# Tasks

Paths are in `ui/dashboard/src/components` unless they start with `ui/`. `mockups/README.md` says which file shows which page. Each task updates the tests of the components it touches. "Looks right" means compared with the mockup at 360px, 768px, 901px and 1440px in the light theme, and at 360px and 1440px in the dark theme.

## 1. Foundation

- [x] 1.1 Take screenshots of every page at 360px and 1440px with example data, before any change, and keep them outside the repository. Verify there is one pair per address in `App.tsx`.
- [x] 1.2 Add the new tokens for both themes and the shared ledger classes to `DesignSystem.css`: page header, section head, figures, ruled table and rows, status label, tabs, option buttons and actions menu. Verify the test suite and `npm run build` pass, that no page changed yet, and that every text token has a contrast of at least 4.5:1 on its background in both themes.
- [x] 1.3 Describe the dashboard's look, its shared classes and the rules for colour in `ui/DESIGN.md`. Verify every token and class it names exists in `DesignSystem.css`.

## 2. App shell

- [x] 2.1 Restyle the sidebar, drawer, top bar, workspace and user menus in `LayoutUnified`, and `NotificationBell` with its invitation actions. Verify their tests pass, that the drawer still closes by tap, choice and Escape, and that both look right.
- [x] 2.2 Remove the GitHub link from `Footer` and replace its test with one that finds Terms and Privacy and no GitHub link. Verify a search finds no GitHub link or icon left in `ui/dashboard/src`.
- [x] 2.3 Restyle `Dropdown`, `RefreshButton`, `LoadingSpinner`, `DevelopmentBanner`, text fields, checkboxes, radios, switches and dialogs. Verify their tests pass, and that inputs and dropdowns in one form row have equal heights.

## 3. Dashboard and the switchable chart

- [x] 3.1 Build the shared figures-and-chart component, with Area, Bar and Line kept. Verify with tests that Clicks is selected first, that each choice changes the title, values, peak and average, that the selected button has `aria-pressed`, that Visitors shows its explanation, and that figures without daily values are not buttons.
- [x] 3.2 Rebuild the top of `DashboardUnified` with the attention strip above the figures, and Clicks, Conversions and Net revenue leading (replaced by 10.1). Verify with tests for the section order, a workspace without conversions, revenue in two currencies, a period change that keeps the selection, and a workspace whose analytics are paused.
- [x] 3.3 Rebuild Top Performing Routes, and the lists in `ClickInsights`, `ConversionsTile`, the heatmap and the map section. Move the page's `<style>` string into a CSS file. Verify their tests pass, that a lone section takes the whole row, that Clicks is visible in every route row at 360px, and that it looks right.

## 4. Routes

- [x] 4.1 Restyle `RoutesPage`, `RoutesList`, `RouteActionsMenu` and `RouteIcon` as ruled rows, and ruled cells in the Grid layout. Verify their tests pass, including selection, Compare from two routes, the 44px selection area, blocked, read-only and plan-suspended routes, and that both layouts look right.
- [x] 4.2 Rebuild `RouteDetail` with the shared figures and chart, and restyle Variants, `RouteConversions` and `RouteConversionStat`. Verify their tests pass, and with new tests that the selected figure is kept when switching compared routes.
- [x] 4.3 Restyle `RoutesRail` beside the analytics and as a strip on phones. Verify that it stays in view while scrolling, is dimmed while editing, and looks right.
- [x] 4.4 Rebuild `RouteForm` with the short address, fixed values as text when editing, a value on each closed section and a save bar that stays in view. Verify with tests for each of these and for an error inside a closed section, and that the existing tests pass.
- [x] 4.5 Restyle `ConditionsEditor` and its policy editor. Verify its tests pass, and at 360px that a route with two conditions can be created and edited.
- [x] 4.6 Rebuild the layout of `QRCodeDesigner`, with the preview in view beside the settings and first on phones, and names for the preset colours. Verify its tests pass, that the downloaded SVG is the same as before for the same settings, and that nothing is cut off at 360px.

## 5. Domains, Workspaces, Clickstream

- [x] 5.1 Rebuild `Domains` as ruled rows with DNS instructions open while a domain is not verified, and restyle its dialogs. Move its `<style>` string into a CSS file. Verify with tests for a verified, a pending and a failed domain, the domain limit and copying a record, and that names fit one line at 360px.
- [x] 5.2 Rebuild `Workspaces` as ruled rows, and restyle the members, invitation, create, edit and delete dialogs. Verify its tests pass for Owner, Admin and Member, and that every dialog fits 360px.
- [x] 5.3 Rebuild `ClickstreamUnified` with a slim row of figures and two-line events, without an inner scrolling box. Verify its tests pass, including device, browser and system icons and pause, that every field is visible at 1440px, and that bot events are named as such.

## 6. Conversions

- [x] 6.1 Rebuild `ConversionList` and `LifecycleActions` with Archive in a menu. Verify their tests pass for Admin and Member and for each status, including activating and suspended by plan.
- [x] 6.2 Restyle `ConversionEditor`, `RoutePicker` and `SecretDialog`. Verify their tests pass, and that steps can be added, moved and removed with the keyboard.
- [x] 6.3 Rebuild `ConversionAnalytics` with the leading figures and the three trends in one section. Verify its tests pass, including filters, currencies and incomplete dates, and that the page is under 3,500px tall at 360px with the example data (4,680px today).
- [x] 6.4 Restyle `ConversionDetail`, `InstallView`, `Snippet` and `EventLog`. Verify their tests pass, and that at 360px code stays inside its block and every event shows its step, status, reason and value.

## 7. AI assistants, Settings and pages outside the shell

- [x] 7.1 Restyle `AiAssistants` and `SettingsUnified` with `PlanCard`, `PlanBilling` and `PlanHints`, and move the `<style>` strings into CSS files. Verify their tests pass, including trial, past-due, over-limit and self-hosted plans, that both columns are 820px wide, and that plan descriptions use the full width at 360px.
- [x] 7.2 Add the shared frame and use it for `InitializationWizard`, `InviteAccept`, `LoggedOut`, `AccountSuspended` and `KeycloakError`. Verify their tests pass, and that the logo, rule and column are in the same places on all five.

## 8. Clean up

- [x] 8.1 Delete the old card, stat and chart styles and every other class in the dashboard's CSS that nothing uses. Verify a search finds a use for each remaining class, that no `<style>` string is left in a component, and that the CSS has fewer lines than the 9,504 of today.

## 9. Integration checks

- [x] 9.1 Run the full test suite and the production build. Verify both pass without new warnings.
- [x] 9.2 Open every page with example data at 360, 768, 901, 1024 and 1440px. Verify there is no sideways scrolling, no cut-off element and no console error, and look at every screenshot next to the mockup and the one from 1.1.
- [x] 9.3 Run an accessibility check for WCAG A and AA on every page in both themes. Verify there are no violations.
- [x] 9.4 Go through every page at 360px and 1440px with the keyboard only, with dialogs and menus. Verify each control works and shows its focus, and that closed menus and dialogs never get it.
- [x] 9.5 Read the pages against every requirement in this change and in the unchanged dashboard specs. Verify that no field, action, state or message was lost.

## 10. Dashboard layout from Lens

- [x] 10.1 Put Clicks in one row of tabs with Sessions, Visitors, Human and Bot, and Net revenue, Conversions, Sessions per click, Active Routes and Needs Attention beside the chart. Verify with tests for the order of the tabs and of the figures beside the chart, with and without conversions, and at five widths in both themes that nothing is cut off.
- [x] 10.2 Use the same row of tabs in route analytics, with Conversions at its end. Verify with tests, and that the chart is drawn at 360 to 1440px with and without the comparison rail.
- [x] 10.3 Let hours in the activity heatmap be pointed at, focused and selected, with their clicks below the grid. Verify with a test for each and for the arrow keys, and in a browser on both pages.
