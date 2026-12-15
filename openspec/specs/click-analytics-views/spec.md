# click-analytics-views Specification

## Purpose

Defines which click figures and charts the Dashboard and route analytics show, and how they name clicks, unique clicks and visitors so that each figure means what its label says.

## Requirements

### Requirement: Visitors shown beside clicks
The Dashboard and route analytics SHALL show a Visitors figure: the distinct IPs that clicked in the selected period, counted once across the whole period. It SHALL be compared with the preceding period of equal length, like the other key figures.

#### Scenario: Daily returning visitor
- **WHEN** one visitor clicks a route once a day for 7 days and the period is 7 days
- **THEN** the route shows 7 clicks and 1 visitor

### Requirement: Session-based unique clicks are labelled as sessions
The figure that counts a visitor's first click on a route within 30 minutes SHALL be labelled Sessions, not Unique Clicks. Its rate SHALL be labelled as sessions per click. No figure SHALL be labelled unique unless it counts each visitor once over the period.

#### Scenario: Tile labels
- **WHEN** a member opens the Dashboard
- **THEN** it shows Clicks, Sessions and Visitors, and no tile reads Unique Clicks

### Requirement: Activity heatmap
The Dashboard and route analytics SHALL show an activity heatmap of clicks by day of week and hour of day for the selected period, in the member's local time zone. The 24H period SHALL NOT show the heatmap.

#### Scenario: Weekday mornings
- **WHEN** most of a route's clicks in the last 30 days were made on weekdays between 8 and 10 in the member's time zone
- **THEN** the heatmap's darkest cells are the weekday rows at 8 and 9

#### Scenario: Time zone
- **WHEN** a click made at 07:00 UTC is viewed by a member whose time zone is UTC+2
- **THEN** it is counted in the 9:00 column

### Requirement: Top destinations
The Dashboard and route analytics SHALL show a Top Destinations list of the destination URLs clicks were sent to in the selected period, with clicks and sessions for each, largest first. Route analytics SHALL show it only when the route sent clicks to more than one destination in the period.

#### Scenario: Route with rules
- **WHEN** a route sent 300 clicks to destination A and 100 to destination B in the period
- **THEN** its Top Destinations list shows A with 300 clicks, then B with 100

#### Scenario: Single destination
- **WHEN** every click on a route in the period went to one destination
- **THEN** its analytics do not show Top Destinations

### Requirement: Route analytics that fail to load
When a route's analytics cannot be loaded, route analytics SHALL say so and offer a retry. It SHALL NOT show placeholder text promising that analytics will appear. A route with no clicks in the period SHALL show its charts with zero values or their empty states.

#### Scenario: Load error
- **WHEN** a route's analytics request fails
- **THEN** the view says the analytics could not be loaded and offers Retry

#### Scenario: No clicks yet
- **WHEN** a new route has no clicks in the period
- **THEN** its analytics show 0 clicks and each chart's empty state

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
