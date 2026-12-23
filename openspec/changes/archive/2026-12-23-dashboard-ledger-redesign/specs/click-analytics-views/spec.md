# Spec Delta

## ADDED Requirements

### Requirement: Key figures switch the chart
On the Dashboard and route analytics, Clicks, Sessions, Visitors, Human and Bot SHALL be selectable, with Clicks selected at first. Selecting one SHALL redraw the chart over time with that figure's daily values and update the chart's title, peak and average. The selected figure SHALL be marked by more than colour and announced as selected. Figures without a daily series SHALL NOT look selectable.

#### Scenario: Select Sessions
- **WHEN** a member selects Sessions on the Dashboard
- **THEN** the chart is titled "Sessions Over Time", draws sessions per day, and shows their peak and daily average

#### Scenario: Selection survives a new period
- **GIVEN** Bot is selected
- **WHEN** the member changes the period from 7 to 30 days
- **THEN** the chart shows bot clicks per day for the 30 days

#### Scenario: Selection survives a switch of compared route
- **GIVEN** a comparison of `alpha` and `beta` with Visitors selected
- **WHEN** the member selects `beta`
- **THEN** the chart shows `beta`'s visitors per day

#### Scenario: Net revenue
- **WHEN** the Dashboard shows net revenue
- **THEN** it is a plain figure that cannot be selected

### Requirement: Daily visitors are explained
While Visitors is selected, the chart SHALL say that a visitor who returns on another day is counted on each of those days, because the days then add up to more than the period's Visitors figure.

#### Scenario: Returning visitor
- **GIVEN** one visitor clicked on each of 7 days
- **WHEN** a member selects Visitors for 7 days
- **THEN** the figure shows 1, each day shows 1, and the explanation is shown with the chart

### Requirement: Dashboard figures around the chart
The Dashboard SHALL show Clicks, Sessions, Visitors, Human and Bot as one row of equal tabs directly above the chart over time, with Clicks first. Beside the chart it SHALL show Net revenue per currency, Conversions, Sessions per click and Active Routes, none of them selectable. At viewport widths of 1300px and below, these SHALL follow the chart instead. When a workspace has no conversions defined, Net revenue and Conversions SHALL be left out without a gap.

#### Scenario: Workspace with revenue
- **WHEN** a member opens the Dashboard of a workspace with conversions and revenue on a 1440px-wide viewport
- **THEN** the five tabs are in one row above the chart, and Net revenue, Conversions, Sessions per click and Active Routes are to the right of the chart

#### Scenario: Workspace without conversions
- **WHEN** a member opens the Dashboard of a workspace without conversions
- **THEN** Sessions per click and Active Routes are beside the chart, and no empty space is left for the others

#### Scenario: Phone
- **WHEN** a member opens the Dashboard on a 360px-wide viewport
- **THEN** the tabs come first, then the chart, then the other figures

### Requirement: Route figures in one row
Route analytics SHALL show Clicks, Sessions, Visitors, Human and Bot as one row of equal tabs directly above the chart over time, with Clicks first. The route's Conversions figure, when there is one, SHALL end that row and SHALL NOT be selectable. Where the row does not fit, it SHALL wrap to two columns.

#### Scenario: Route with a conversion
- **WHEN** a member opens the analytics of a route that an active conversion covers, on a 1440px-wide viewport
- **THEN** the five tabs and Conversions are in one row above the chart

### Requirement: Heatmap hours can be pointed at and selected
The activity heatmap on the Dashboard and route analytics SHALL show the weekday, hour and clicks of an hour below the grid while it is pointed at or focused. Selecting an hour SHALL mark it and keep its clicks shown when nothing else is pointed at; selecting it again SHALL clear it. The arrow keys SHALL move between hours, and the grid SHALL be a single stop for the Tab key.

#### Scenario: Point at an hour
- **WHEN** a member points at Tuesday 9:00, which had 95 clicks
- **THEN** "Tue 09:00 · 95 clicks" is shown below the grid

#### Scenario: Select on a phone
- **WHEN** a member taps an hour
- **THEN** the hour is marked and its clicks are shown below the grid

### Requirement: Clickstream shows whole events
The Clickstream SHALL show every recorded field of an event without a table that scrolls sideways and without a scrolling area inside the page. Bot events SHALL be labelled as bots and SHALL NOT be dimmed below readable contrast.

#### Scenario: Desktop
- **WHEN** a member opens the Clickstream on a 1440px-wide viewport
- **THEN** each event's time, route, destination, place, device, browser, system, IP address and type are visible without scrolling sideways

#### Scenario: Bot event
- **WHEN** an event came from a bot
- **THEN** its row says so in readable text

## MODIFIED Requirements

### Requirement: Dashboard sections, most useful first
The Dashboard SHALL show, from the top: its key figures with the chart over time and any Needs Attention list, Top Performing Routes, Traffic Sources beside Top Countries, Top Destinations beside Conversions, Devices beside Browsers, the activity heatmap, and the world map. A section that is not shown SHALL leave no space behind.

#### Scenario: Dashboard order
- **WHEN** a member opens the Dashboard for a workspace with clicks, conversions and no items needing attention
- **THEN** Clicks Over Time follows the row of tabs directly, and Top Performing Routes follows Clicks Over Time

### Requirement: Needs Attention only when needed
The Dashboard SHALL list blocked routes and unverified domains in a compact list after the figures beside the chart, and only when there is at least one. When nothing needs attention, it SHALL show nothing.

#### Scenario: All clear
- **WHEN** no route is blocked and no domain is unverified
- **THEN** the Dashboard shows no Needs Attention list or card

#### Scenario: Blocked route
- **WHEN** one route is blocked
- **THEN** the list beside the chart names that route and links to its analytics
