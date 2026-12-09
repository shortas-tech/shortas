# Spec Delta

## MODIFIED Requirements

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
