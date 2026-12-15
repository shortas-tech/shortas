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
