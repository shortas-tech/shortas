# click-analytics Specification

## MODIFIED Requirements

### Requirement: Statistics filter by workspace, route and period
Every click statistic SHALL be for one workspace, and SHALL be filterable by one or more of its routes and by a date or time period. It SHALL include only clicks matching all given filters.

#### Scenario: Workspace filter
- **WHEN** statistics are requested for workspace W over a month
- **THEN** only clicks on routes of workspace W in that month are counted

#### Scenario: Several routes
- **WHEN** per-route statistics are requested for routes R1 and R2
- **THEN** each of R1 and R2 that has clicks in the period is returned with its own counts, and no other route is

## ADDED Requirements

### Requirement: Clicks of a moved route
Statistics and the click list of a single route SHALL include its clicks from before it was moved to its current workspace. Totals of a workspace SHALL count each click in the workspace the route was in when it was clicked.

#### Scenario: Route after a move
- **GIVEN** a route got 40 clicks in workspace A, was moved to B, and got 2 more
- **WHEN** a member of B opens the route's statistics
- **THEN** they show 42 clicks

#### Scenario: Workspace totals after a move
- **GIVEN** the same route
- **WHEN** members open the Dashboards of A and B for that period
- **THEN** the route's clicks add 40 to the total of A and 2 to the total of B
