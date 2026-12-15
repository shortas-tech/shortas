# Spec Delta

## ADDED Requirements

### Requirement: Dashboard sections, most useful first
The Dashboard SHALL show, from the top: its key figures with any Needs Attention strip, Clicks Over Time, Top Performing Routes, Traffic Sources beside Top Countries, Top Destinations beside Conversions, Devices beside Browsers, the activity heatmap, and the world map. A section that is not shown SHALL leave no space behind.

#### Scenario: Dashboard order
- **WHEN** a member opens the Dashboard for a workspace with clicks, conversions and no items needing attention
- **THEN** Clicks Over Time follows the key figures directly, and Top Performing Routes follows Clicks Over Time

### Requirement: Route analytics sections, most useful first
Route analytics SHALL show, from the top: the key figures, Clicks Over Time, Variants, Traffic Sources beside Top Countries, Top Destinations beside Conversions, Devices beside Browsers, the activity heatmap, and the world map. A section that is not shown SHALL leave no space behind.

#### Scenario: Route without variants
- **WHEN** a member opens the analytics of a route without conditional routing
- **THEN** Traffic Sources and Top Countries follow Clicks Over Time directly

### Requirement: Lone cards use the whole row
When only one card of a side-by-side pair is shown, it SHALL take the full width of its row instead of leaving the other half empty. On narrow viewports, where pairs already stack, nothing changes.

#### Scenario: Single destination
- **WHEN** a route sent all clicks in the period to one destination and has no conversions
- **THEN** neither Top Destinations nor Conversions is shown, and no empty row is left in their place

#### Scenario: Destinations without conversions
- **WHEN** a workspace has no conversions in the period
- **THEN** the Dashboard's Top Destinations card spans the full width of its row

### Requirement: Needs Attention only when needed
The Dashboard SHALL list blocked routes and unverified domains in a compact strip below the key figures, and only when there is at least one. When nothing needs attention, it SHALL show nothing.

#### Scenario: All clear
- **WHEN** no route is blocked and no domain is unverified
- **THEN** the Dashboard shows no Needs Attention strip or card

#### Scenario: Blocked route
- **WHEN** one route is blocked
- **THEN** the strip below the key figures names that route and links to its analytics
