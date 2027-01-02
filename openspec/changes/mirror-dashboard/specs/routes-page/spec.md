# Spec Delta

## ADDED Requirements

### Requirement: Revenue on route cards
When the workspace has conversions, each route card SHALL show the route's conversions and net revenue beside its clicks, for the same period. With revenue in several currencies, it SHALL show the one chosen on the page. Without conversions, or while analytics are paused, the cards SHALL show neither. The cards SHALL be shown before these figures arrive.

#### Scenario: Route with sales
- **GIVEN** a route with 2,840 clicks, 114 conversions and 5,586 EUR in the last 30 days
- **WHEN** a member views the Routes page for 30 days
- **THEN** its card shows all three

#### Scenario: No conversions in the workspace
- **WHEN** a member of a workspace without conversions opens the Routes page
- **THEN** the cards show clicks and no revenue

#### Scenario: Figures fail to load
- **WHEN** the request for revenue fails
- **THEN** the cards stay usable and show revenue as unavailable, not as zero
