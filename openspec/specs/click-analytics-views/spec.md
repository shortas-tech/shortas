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
The Dashboard SHALL show, from the top: its key figures with the chart over time and any Needs Attention list, Top Performing Routes, Traffic Sources beside Top Countries, Top Destinations beside Conversions, Devices beside Browsers, the activity heatmap, and the world map. A section that is not shown SHALL leave no space behind.

#### Scenario: Dashboard order
- **WHEN** a member opens the Dashboard for a workspace with clicks, conversions and no items needing attention
- **THEN** Clicks Over Time follows the row of tabs directly, and Top Performing Routes follows Clicks Over Time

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
The Dashboard SHALL list blocked routes and unverified domains in a compact list after the figures beside the chart, and only when there is at least one. When nothing needs attention, it SHALL show nothing.

#### Scenario: All clear
- **WHEN** no route is blocked and no domain is unverified
- **THEN** the Dashboard shows no Needs Attention list or card

#### Scenario: Blocked route
- **WHEN** one route is blocked
- **THEN** the list beside the chart names that route and links to its analytics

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

### Requirement: Clickstream shows a route as one address
Each Clickstream event SHALL show its route as one address, the domain and the path joined by exactly one slash, without a scheme. The path SHALL stand out from the domain. A long address SHALL be shown whole, and SHALL wrap after a slash before it wraps inside a path segment. Selecting and copying it SHALL give the address without added spaces.

#### Scenario: Short address
- **WHEN** the Clickstream lists a click on the route `spring-sale` of `go.acme.com`
- **THEN** its row shows `go.acme.com/spring-sale`

#### Scenario: Path stored with a slash
- **WHEN** the route's path is stored as `/spring-sale`
- **THEN** its row shows `go.acme.com/spring-sale` with one slash

#### Scenario: Long address
- **WHEN** the address `links.brightside.agency/clients/northwind/summer-lookbook-2026` does not fit on one line
- **THEN** it wraps after a slash and every character is visible

#### Scenario: Domain unknown
- **WHEN** an event has a path but no domain
- **THEN** its row shows the path alone, without a leading slash

#### Scenario: Route unknown
- **WHEN** an event has neither a path nor a domain, for example because the route was deleted
- **THEN** its row shows "Unknown route" and still shows the destination

### Requirement: Clickstream search finds the shown address
The Clickstream search SHALL match the route's address as it is shown, in addition to the destination, city and country, and SHALL ignore letter case. It SHALL match a country by its name, by its code, and by the place as it is shown.

#### Scenario: Search across the slash
- **WHEN** a member searches for `go.acme.com/spring`
- **THEN** events of `go.acme.com/spring-sale` are listed

#### Scenario: Search by one part
- **WHEN** a member searches for `spring-sale` or for `go.acme.com`
- **THEN** events of `go.acme.com/spring-sale` are listed

#### Scenario: Search by country
- **WHEN** a member searches for `germany`, `DE` or `Germany, Ber`
- **THEN** an event shown as "Germany, Berlin" is listed

### Requirement: Clickstream rows are evenly spaced
Clickstream events SHALL have the same space above their content as below it, on every row. The key figures, the section heading and the event rows SHALL share one left edge. The tint of a bot row SHALL extend past its content on both sides without moving that content out of its column.

#### Scenario: Rows of different heights
- **WHEN** a member views a one-line address, a wrapped address and a bot event on a 1440px-wide viewport
- **THEN** the space between each row's content and its lines is the same on all three

#### Scenario: Bot event
- **WHEN** a bot event is listed between two other events
- **THEN** its time starts at the same position as theirs, with tint visible to its left

#### Scenario: Phone
- **WHEN** a member opens the Clickstream on a 360px-wide viewport
- **THEN** each event uses the full width, its time is fully visible, and the page does not scroll sideways

### Requirement: Clickstream shows a click's place by name
Each Clickstream event SHALL show its place as the country's English name followed by the city, separated by a comma. When the city is not known, it SHALL show the country alone.

#### Scenario: Country and city known
- **WHEN** a click was recorded with country `de` and location `Berlin`
- **THEN** its row shows "Germany, Berlin"

#### Scenario: City not known
- **WHEN** a click was recorded with country `gb` and its location is empty or "Unknown"
- **THEN** its row shows "United Kingdom", without a comma or "Unknown"

#### Scenario: Nothing known
- **WHEN** a click was recorded with neither a country nor a location
- **THEN** its row shows "Unknown" once

#### Scenario: Only the city known
- **WHEN** a click was recorded with location `Berlin` and no country
- **THEN** its row shows "Unknown, Berlin"

### Requirement: Countries shown by name
Wherever the dashboard shows a country, it SHALL show the English name of every assigned ISO 3166-1 country code. A code without a name SHALL be shown in capitals.

#### Scenario: Small country
- **WHEN** Top Countries lists clicks recorded with country `sg`
- **THEN** they are listed as "Singapore"

#### Scenario: Bahrain
- **WHEN** clicks are recorded with country `bh`
- **THEN** they are listed as "Bahrain", and Bhutan is not coloured on the map for them

#### Scenario: Unassigned code
- **WHEN** a click is recorded with country `zz`
- **THEN** its country is shown as "ZZ"

### Requirement: Top Performing Routes shows one address per route
Top Performing Routes SHALL show each route in one column as its domain and path joined by exactly one slash, without a scheme. The address SHALL link to the route's analytics. A long address SHALL be shown whole without the page scrolling sideways.

#### Scenario: Short address
- **WHEN** the list holds the route `spring-sale` of `go.acme.com`
- **THEN** its row shows `go.acme.com/spring-sale` in one column headed Route, and there is no Domain column

#### Scenario: Same path on two domains
- **WHEN** the list holds `sale` of `go.acme.com` and `sale` of `links.acme.com`
- **THEN** the two links have different names

#### Scenario: Domain unknown
- **WHEN** a route has a path but no domain
- **THEN** its row shows the path alone, without a leading slash

#### Scenario: Route unknown
- **WHEN** a route has neither a path nor a domain
- **THEN** its row shows "Unknown route"

#### Scenario: Phone
- **WHEN** a member views the list on a 360px-wide viewport
- **THEN** each route shows its address once beside its clicks, and the page does not scroll sideways

### Requirement: Clickstream updates itself without piling up
While live, the Clickstream SHALL load new clicks 5 seconds after the previous answer arrived, and SHALL NOT ask again while an answer is outstanding. An answer for a period or workspace that is no longer selected SHALL NOT be shown.

#### Scenario: Slow answers
- **WHEN** each answer takes 8 seconds
- **THEN** there is never more than one automatic request at a time

#### Scenario: Period changed while loading
- **WHEN** a member switches from 30D to 1H and the answer for 30D arrives last
- **THEN** the page shows the clicks of 1H

### Requirement: Clickstream rests in a hidden tab
The Clickstream SHALL NOT load clicks while its browser tab is hidden. When the tab is shown again and the page is live, it SHALL load the newest clicks at once.

#### Scenario: Tab in the background
- **WHEN** a member leaves the live Clickstream in a hidden tab for 10 minutes
- **THEN** no clicks are requested in that time, and they are loaded as soon as the tab is shown

#### Scenario: Paused page
- **WHEN** a member pauses the Clickstream, hides the tab and shows it again
- **THEN** nothing is loaded until they resume or refresh

### Requirement: Clickstream keeps its clicks when an update fails
When an automatic update fails, the Clickstream SHALL keep showing the clicks and figures it has, and SHALL try again at the next update.

#### Scenario: One failed update
- **WHEN** the page shows 100 clicks and the next update fails
- **THEN** the 100 clicks stay on the page, and the following update replaces them
