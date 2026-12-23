# Spec Delta

## ADDED Requirements

### Requirement: Short address shown while creating a route
The create route form SHALL show the full short address the route will have, from the chosen domain and the typed link, and update it as either changes.

#### Scenario: Typing a link
- **GIVEN** the domain `go.northwind.example` is chosen
- **WHEN** the member types `spring-sale`
- **THEN** the form shows `go.northwind.example/spring-sale`

### Requirement: Fixed values shown as text when editing
The edit route form SHALL show the workspace, domain and short link as plain text rather than disabled fields, and SHALL say once that they cannot be changed after creation.

#### Scenario: Edit a route
- **WHEN** a member opens `/routes/<id>/edit`
- **THEN** the workspace, domain and link are readable text, and the destination is an editable field

### Requirement: Closed form sections show their value
Redirect Options, Conditional Routes, and Tags & Options in the route form SHALL each open and close, and SHALL show a short summary of their current value while closed. A section with an invalid field SHALL open when the form is submitted.

#### Scenario: Route with conditions
- **WHEN** a member opens the form of a route with two conditions and closes Conditional Routes
- **THEN** its heading shows "2 conditions"

#### Scenario: Error in a closed section
- **GIVEN** Enable OpenGraph is on, its preview title is empty, and Tags & Options is closed
- **WHEN** the member submits the form
- **THEN** the section opens and shows the error at the preview title

### Requirement: QR preview stays in view
The QR designer SHALL keep the preview in view beside the settings while they scroll on wide viewports, and SHALL show it before the settings at 900px and below.

#### Scenario: Phone
- **WHEN** a member opens a route's QR designer on a 360px-wide viewport
- **THEN** the preview comes before the settings

## MODIFIED Requirements

### Requirement: Route cards
At `/routes`, the Routes page SHALL show the current workspace's routes using the full width of the content area, each as one entry, called its card: a ruled row in the List layout and a ruled cell in the Grid layout. Each card SHALL show a selection checkbox, the route's favicon (or a link icon when it has none), its link, its status, its short URL, its destination, its click count and an actions menu button. Selecting a card outside its checkbox and actions menu SHALL open that route's analytics view on its own, without the route rail.

#### Scenario: Cards on desktop
- **GIVEN** a viewport wider than 900px and a workspace with routes
- **WHEN** the user opens `/routes`
- **THEN** route cards fill the content width, each showing a checkbox, link, status, short URL, destination and clicks, and no other route list is shown beside them

#### Scenario: Open a route
- **GIVEN** the route cards are shown
- **WHEN** the user selects the card for route `my-link`
- **THEN** the URL becomes `/routes/<id of my-link>`, its analytics are shown, and no route rail is shown

### Requirement: Route analytics spacing matches the Dashboard
In the route analytics view, the gap between the period selector and the rule above the key figures, and the gap below the last section, SHALL match the Dashboard page's spacing. No other divider SHALL be drawn between the header and the key figures.

#### Scenario: Header and stat cards
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens a route's analytics
- **THEN** one rule is shown between the header and the key figures, and its distance from the period selector equals the Dashboard's
