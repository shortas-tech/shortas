# Spec Delta

## ADDED Requirements

### Requirement: Periods cover whole days
On the Dashboard, the Routes page and route analytics, 7, 30 and 90 days SHALL cover exactly that many UTC days, today included. 24H SHALL cover today and the day before. Clicks, conversions and revenue on a page SHALL cover the same days. The preceding period SHALL be equally long and end the day before the period starts.

#### Scenario: Thirty days
- **WHEN** a member selects 30 days on 1 January 2027
- **THEN** every figure and chart covers 3 December 2026 to 1 January 2027, and changes compare with 3 November to 2 December 2026

#### Scenario: Same days for a route
- **WHEN** a member views a route's clicks and conversions for 30 days
- **THEN** both cover the same 30 days

### Requirement: The Dashboard says which days it shows
The Dashboard and route analytics SHALL state the first and last day of the selected period beside or below the page title, and that days are counted in UTC.

#### Scenario: Period dates
- **WHEN** a member selects 30 days on 1 January 2027
- **THEN** the page shows "Dec 3 – Jan 1 (UTC)"

### Requirement: Clicks and revenue per day share their dates
When there is revenue in the period, the chart over time on the Dashboard and on route analytics SHALL draw net revenue per day below the selected click figure, over the same dates, each with its own scale and its own name. Pointing at, tapping or moving to a day with the arrow keys SHALL show both amounts for that day.

#### Scenario: Point at a day
- **WHEN** a member points at 20 December, which had 1,240 clicks and 381 EUR
- **THEN** the date, 1,240 clicks and €381 are shown

#### Scenario: No revenue
- **WHEN** the period has no revenue
- **THEN** only the click figure is drawn, across the full height

## MODIFIED Requirements

### Requirement: Dashboard sections, most useful first
The Dashboard SHALL show, from the top: any Needs Attention list, its key figures, the link ranking with any invitation, the chart over time, Traffic Sources beside Top Countries, Top Destinations beside Conversions, Devices beside Browsers, the activity heatmap, and the world map. A section that is not shown SHALL leave no space behind.

#### Scenario: Dashboard order
- **WHEN** a member opens the Dashboard for a workspace with clicks, conversions and no items needing attention
- **THEN** the key figures come first, the link ranking follows them directly, and the chart over time follows the ranking

#### Scenario: Laptop screen
- **WHEN** a member opens the Dashboard of a workspace with six routes on a 1440px by 900px viewport
- **THEN** all six rows of the ranking are visible without scrolling

### Requirement: Needs Attention only when needed
The Dashboard SHALL list blocked routes and unverified domains in a compact list above the key figures, and only when there is at least one. When nothing needs attention, it SHALL show nothing.

#### Scenario: All clear
- **WHEN** no route is blocked and no domain is unverified
- **THEN** the Dashboard shows no Needs Attention list or card

#### Scenario: Blocked route
- **WHEN** one route is blocked
- **THEN** the list above the key figures names that route and links to its analytics

### Requirement: Dashboard figures around the chart
The Dashboard SHALL show Clicks, Conversions and Net revenue as its leading figures, with Sessions, Visitors, Human, Bot, Sessions per click and Active Routes smaller beside them. Above the chart over time it SHALL offer Clicks, Sessions, Visitors, Human and Bot as one row of choices, with Clicks first. When a workspace has no conversions defined, Net revenue and Conversions SHALL be left out without a gap.

#### Scenario: Workspace with revenue
- **WHEN** a member opens the Dashboard of a workspace with conversions and revenue on a 1440px-wide viewport
- **THEN** Clicks, Conversions and Net revenue are in one row above the ranking, each with its change against the preceding period

#### Scenario: Workspace without conversions
- **WHEN** a member opens the Dashboard of a workspace without conversions
- **THEN** Clicks leads, the smaller figures are beside it, and no empty space is left for the others

#### Scenario: Phone
- **WHEN** a member opens the Dashboard on a 360px-wide viewport
- **THEN** the leading figures come first, one below the other, then the ranking, then the choices with the chart

## REMOVED Requirements

### Requirement: Top Performing Routes shows one address per route
**Reason**: The link ranking replaces Top Performing Routes. Its own requirements cover names, links and phones.
**Migration**: None for customers. A route's visitors, human and bot clicks, countries and devices are on its analytics page.
