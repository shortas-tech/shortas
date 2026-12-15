# Spec Delta

## MODIFIED Requirements

### Requirement: Route conversions
Route analytics SHALL show conversions driven by that route, per conversion, in a Conversions card, but only when the route had conversions in the period. When an active conversion covers the route, its key figures SHALL include a Conversions tile with the period's total. When that total is zero, the tile SHALL link to setup. Route analytics of a route that no active conversion covers SHALL show neither the tile nor the card.

#### Scenario: Covered route without conversions
- **WHEN** a covered route has no conversions in the period
- **THEN** its Conversions tile shows 0 and links to setup, and no Conversions card is shown

#### Scenario: Route not tracked
- **WHEN** no active conversion covers the route
- **THEN** its analytics show no Conversions tile and no Conversions card

#### Scenario: Route with conversions
- **WHEN** a covered route had 12 conversions in the period
- **THEN** its Conversions tile shows 12 and the Conversions card lists them per conversion

### Requirement: Dashboard tile
The main dashboard SHALL show conversions for the current workspace and period. When the workspace has conversions defined, its key figures SHALL include a Conversions tile and, for each currency with revenue, a net revenue tile. A Conversions card listing the top conversions SHALL be shown only when there were conversions in the period. When the workspace has no conversions defined, members who can manage conversions SHALL see a one-line offer to create one, and other members SHALL see nothing.

#### Scenario: No conversions defined
- **WHEN** the workspace has none and the member can manage conversions
- **THEN** a single line offers to create one, and no Conversions card or tile is shown

#### Scenario: No conversions defined, read-only member
- **WHEN** the workspace has none and the member cannot manage conversions
- **THEN** nothing about conversions is shown

#### Scenario: Conversions defined but none in the period
- **WHEN** the workspace has conversions defined but none occurred in the period
- **THEN** the Conversions tile shows 0 and no Conversions card is shown
