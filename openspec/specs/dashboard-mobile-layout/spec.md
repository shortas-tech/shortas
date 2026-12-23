# dashboard-mobile-layout Specification

## Purpose

Defines how the dashboard's app shell (navigation, topbar, content area) and the Dashboard page's analytics visualisations adapt to narrow, touch-only viewports so the product is fully usable on phones.

## Requirements

### Requirement: Navigation reachable on narrow viewports
At viewport widths of 900px and below, the system SHALL show a menu button in the topbar that opens the main navigation as an off-canvas drawer, so navigation is reachable without hover.

#### Scenario: Open navigation on a phone
- **GIVEN** a viewport 375px wide on a touch device
- **WHEN** the user taps the menu button in the topbar
- **THEN** a drawer slides in containing Dashboard, Routes, Domains, Workspaces, Clickstream, Settings, and the theme toggle

#### Scenario: Navigation hidden by default
- **GIVEN** a viewport 900px wide or narrower
- **WHEN** any page loads
- **THEN** the navigation drawer is closed and page content uses the full viewport width

#### Scenario: Desktop unchanged
- **GIVEN** a viewport wider than 900px
- **WHEN** any page loads
- **THEN** the sidebar is permanently visible and no menu button is shown

### Requirement: Navigation drawer dismissal
The navigation drawer SHALL close when the user taps outside it, selects a navigation destination, or presses Escape.

#### Scenario: Tap backdrop
- **GIVEN** the navigation drawer is open
- **WHEN** the user taps the area outside the drawer
- **THEN** the drawer closes

#### Scenario: Navigate to a page
- **GIVEN** the navigation drawer is open
- **WHEN** the user taps "Routes"
- **THEN** the Routes page is shown and the drawer is closed

#### Scenario: Press Escape
- **GIVEN** the navigation drawer is open
- **WHEN** the user presses Escape
- **THEN** the drawer closes

### Requirement: Background does not scroll behind open drawer
While the navigation drawer is open, the page content behind it SHALL NOT scroll.

#### Scenario: Swipe on open drawer
- **GIVEN** the navigation drawer is open on a long page
- **WHEN** the user swipes vertically
- **THEN** the underlying page keeps its scroll position

#### Scenario: Scroll restored on close
- **GIVEN** the navigation drawer was open
- **WHEN** the drawer closes
- **THEN** the page scrolls normally again

### Requirement: Compact topbar on narrow viewports
At viewport widths of 900px and below, the topbar SHALL fit within the viewport width without overflow, with the user menu button showing only its icon.

#### Scenario: Topbar on a phone
- **GIVEN** a viewport 375px wide and a signed-in user with a long email address
- **WHEN** any page loads
- **THEN** the menu button, workspace switcher, notifications, and user menu button are all visible within the viewport and the email is not shown in the button

#### Scenario: User menu still accessible
- **GIVEN** a viewport 375px wide
- **WHEN** the user taps the user menu button
- **THEN** the user menu opens showing username, email, Settings, and Logout, fully within the viewport

### Requirement: Keyboard shortcuts entry hidden on narrow viewports
The navigation SHALL NOT show the keyboard shortcuts entry at viewport widths of 900px and below.

#### Scenario: Drawer contents on a phone
- **GIVEN** a viewport 375px wide
- **WHEN** the user opens the navigation drawer
- **THEN** no "Shortcuts" entry is present

### Requirement: No horizontal page overflow on Dashboard
The Dashboard page SHALL render without horizontal page scrolling at viewport widths down to 360px.

#### Scenario: Dashboard at phone width
- **GIVEN** a viewport 360px wide and a workspace with analytics data in every section
- **WHEN** the Dashboard page loads
- **THEN** the document width equals the viewport width and no content extends beyond the right edge

#### Scenario: Resizing narrower
- **GIVEN** the Dashboard is open in a 1280px wide window
- **WHEN** the window is resized to 375px
- **THEN** all charts and the world map shrink to fit their cards without horizontal page scrolling

### Requirement: World map fits its card
The world map SHALL scale to the width of its card while preserving its aspect ratio, and SHALL NOT render outside its card.

#### Scenario: Map on a phone
- **GIVEN** a viewport 375px wide
- **WHEN** the Geographic Distribution card renders
- **THEN** the whole map is visible within the card, without large empty bands above or below it

#### Scenario: Country details within bounds
- **GIVEN** a viewport 375px wide
- **WHEN** the user taps or hovers a country with click data
- **THEN** the country details tooltip is displayed entirely within the map card

### Requirement: Dashboard charts legible on narrow viewports
Dashboard charts SHALL fit within their cards at viewport widths down to 360px, with labels and legends not clipped.

#### Scenario: Distribution charts on a phone
- **GIVEN** a viewport 360px wide
- **WHEN** the Devices, Browsers and Traffic Sources cards render
- **THEN** each list's icons, names, bars and figures are fully visible inside its card

#### Scenario: Dashboard header controls on a phone
- **GIVEN** a viewport 360px wide
- **WHEN** the Dashboard page loads
- **THEN** the page header, period controls, stat tiles and any Needs Attention strip are fully visible without overlapping or overflowing

### Requirement: Routes views are addressable by URL
Each Routes page view SHALL have its own URL: `/routes` for the list, `/routes/new` for creating a route, `/routes/:id` for a route's analytics, `/routes/:id/edit` for editing it, and `/routes/:id/qr` for its QR designer. Browser back and forward navigation SHALL move between these views.

#### Scenario: Open create form updates the URL
- **GIVEN** the user is on `/routes`
- **WHEN** the user taps "New route"
- **THEN** the URL becomes `/routes/new` and the create form is shown

#### Scenario: Back returns to the previous view
- **GIVEN** the user opened `/routes/:id` from the list
- **WHEN** the user uses the browser or gesture back navigation
- **THEN** the URL becomes `/routes` and the list is shown

#### Scenario: Deep link to a route not in the loaded list
- **GIVEN** a route exists but is not among the routes currently loaded in the list
- **WHEN** the user opens `/routes/:id` for that route
- **THEN** that route's analytics are shown

#### Scenario: Unknown route id
- **GIVEN** no route exists with the given id
- **WHEN** the user opens `/routes/:id`
- **THEN** the user is redirected to `/routes`

#### Scenario: Workspace switch returns to the list
- **GIVEN** the user is viewing `/routes/:id`
- **WHEN** the user switches the current workspace
- **THEN** the URL becomes `/routes`

### Requirement: Navigation after saving a route
After a route is saved, the system SHALL show that route's analytics view.

#### Scenario: Save an edit
- **GIVEN** the user is on `/routes/:id/edit`
- **WHEN** the user saves the form successfully
- **THEN** the URL becomes `/routes/:id`

#### Scenario: Create a route
- **GIVEN** the user is on `/routes/new`
- **WHEN** the user creates a route successfully
- **THEN** the URL becomes `/routes/<new route id>`

### Requirement: Routes page shows one pane at a time on narrow viewports
At viewport widths of 900px and below, the Routes page SHALL show only the route list at `/routes`, and only the detail pane at full viewport width on any other Routes URL, without the route rail. During a comparison at these widths, the compared routes SHALL be shown as a horizontally scrolling strip above the detail pane, from which the user can switch between them. Above 900px, `/routes` SHALL show the route list alone at full content width, other Routes URLs SHALL show the detail pane alone at full content width, and a comparison SHALL show the route rail beside the detail pane.

#### Scenario: Create route on a phone
- **GIVEN** a viewport 375px wide on `/routes`
- **WHEN** the user taps "New route"
- **THEN** the create form fills the viewport width and neither the route list nor the rail is shown

#### Scenario: List shown by default on a phone
- **GIVEN** a viewport 375px wide
- **WHEN** the user opens `/routes`
- **THEN** the route list fills the viewport width

#### Scenario: Desktop list
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens `/routes`
- **THEN** the route list fills the content width and no detail pane is shown

#### Scenario: Desktop unchanged
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens `/routes/new`
- **THEN** the create form fills the content width and no route rail is shown

#### Scenario: Desktop comparison
- **GIVEN** a viewport wider than 900px
- **WHEN** the user compares `alpha` and `beta`
- **THEN** the route rail listing `alpha` and `beta` is shown beside `alpha`'s analytics

#### Scenario: Comparison on a phone
- **GIVEN** a viewport 375px wide comparing `alpha` and `beta`, showing `alpha`
- **WHEN** the user taps `beta` in the strip above the analytics
- **THEN** `beta`'s analytics are shown, the page does not scroll horizontally, and the side rail is not shown

### Requirement: Back to Routes control on narrow viewports
At viewport widths of 900px and below, every Routes detail view SHALL show a control that returns to the route list.

#### Scenario: Return from analytics
- **GIVEN** a viewport 375px wide on `/routes/:id`
- **WHEN** the user taps the back-to-Routes control
- **THEN** the URL becomes `/routes` and the list is shown

### Requirement: Route analytics fit narrow viewports
The route analytics view SHALL render without horizontal page scrolling at viewport widths down to 360px. Its charts and world map SHALL fit within their cards, with labels and legends not clipped.

#### Scenario: Analytics on a small phone
- **GIVEN** a viewport 360px wide
- **WHEN** the user opens `/routes/:id` for a route with click data
- **THEN** the page does not scroll horizontally, and every chart, legend, and the world map stay inside their cards

#### Scenario: Analytics header controls wrap
- **GIVEN** a viewport 360px wide on `/routes/:id`
- **WHEN** the analytics header renders
- **THEN** the Edit, QR Code, time range, and refresh controls are all visible within the viewport width

### Requirement: QR designer reachable from route detail
The route analytics view SHALL include a QR Code action that opens that route's QR designer.

#### Scenario: Open QR designer from analytics
- **GIVEN** the user is on `/routes/:id`
- **WHEN** the user taps "QR Code" in the header
- **THEN** the URL becomes `/routes/:id/qr` and the QR designer is shown

### Requirement: QR designer fits narrow viewports
The QR designer SHALL render without horizontal page scrolling at viewport widths down to 360px.

#### Scenario: QR designer on a small phone
- **GIVEN** a viewport 360px wide
- **WHEN** the user opens `/routes/:id/qr`
- **THEN** the preview and all controls are within the viewport width

### Requirement: Dashboard attention items link to the route
Each route listed in the Dashboard's "needs attention" section SHALL link to that route's analytics view.

#### Scenario: Open an attention item
- **GIVEN** the Dashboard lists a route needing attention
- **WHEN** the user taps it
- **THEN** the URL becomes `/routes/:id` for that route

### Requirement: Route actions menu visible on every device
Each route in the route list SHALL have an actions menu button that is visible without any prior interaction, on devices with and without hover capability.

#### Scenario: Touch device shows the actions button
- **GIVEN** a touch-only device on `/routes`
- **WHEN** the route list renders
- **THEN** each route shows its actions menu button, and opening it offers QR Code, Copy URL, Edit and Delete

#### Scenario: Pointer device shows the actions button
- **GIVEN** a device with hover capability
- **WHEN** the route list renders
- **THEN** each route shows its actions menu button without hovering over the route

### Requirement: Route list fits narrow viewports
At viewport widths down to 360px, the route list at `/routes` SHALL render without horizontal page scrolling. Its toolbar controls, layout switch and pagination SHALL stay within the viewport, and each route SHALL still show its link, status, click count and actions menu button.

#### Scenario: Route list on a small phone
- **GIVEN** a viewport 360px wide and a workspace with routes that have long destinations
- **WHEN** the user opens `/routes`
- **THEN** the page does not scroll horizontally, and each route shows its link, status, clicks and actions menu button

#### Scenario: Toolbar on a small phone
- **GIVEN** a viewport 360px wide
- **WHEN** the user opens `/routes`
- **THEN** the search field, status filter, sort, clicks period, layout switch, New route button and pagination controls are all within the viewport width

### Requirement: Every page fits narrow viewports
Every dashboard page and dialog SHALL render at viewport widths down to 360px without horizontal page scrolling and without content cut off at the right edge. Only code blocks may scroll sideways, inside their own block.

#### Scenario: QR designer
- **WHEN** a member opens a route's QR designer on a 360px-wide viewport
- **THEN** the preview and every setting are fully visible

#### Scenario: Conversion event log
- **WHEN** a member opens a conversion's event log on a 360px-wide viewport
- **THEN** each event's step, status, reason and value are visible without scrolling sideways

### Requirement: Tables stack on narrow viewports
At viewport widths too narrow for its columns, a dashboard table SHALL show each row as stacked lines, with the row's name first and its main figure or status visible, and each other value labelled where its meaning is not clear.

#### Scenario: Plan table
- **WHEN** a user opens Settings on a 360px-wide viewport
- **THEN** each feature's description uses the full width, with its included and in-use values labelled

### Requirement: Names stay readable on narrow viewports
Row actions SHALL NOT squeeze a row's name. A domain, route or conversion name SHALL be shown on one line, cut short with an ellipsis when it does not fit, with the full value available.

#### Scenario: Domain name on a phone
- **WHEN** a member opens Domains on a 360px-wide viewport with the domain `links.northwind.example`
- **THEN** its name is shown on one line in full
