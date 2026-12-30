# click-analytics Specification

## Purpose

Defines what the click statistics report for a workspace or link (totals, unique counts, breakdowns by dimension and over time), how accurate those numbers are, and how long raw click history is kept.

## Requirements

### Requirement: Click totals are exact
Total, unique-visitor (clicks the router flagged as a first visit), bot and human click counts SHALL equal the number of stored clicks that match the query's workspace, route and period. They SHALL NOT depend on how clicks were batched when stored or on when storage parts were merged.

#### Scenario: Totals over many batches
- **WHEN** 10,000 clicks on one route are stored in 50 separate batches
- **THEN** the route's total clicks for that day is 10,000, before and after storage merges

#### Scenario: Bot and human split
- **WHEN** a route receives 300 clicks, 40 of them flagged as bots
- **THEN** its bot clicks are 40 and its human clicks are 260

### Requirement: Unique counts are not inflated
Unique IPs, countries reached and device types SHALL count each distinct value once across the whole queried period, however many hours, days or batches it spans. They MAY be approximate, with an error of no more than 2%.

#### Scenario: Same visitor on several days
- **WHEN** one IP clicks a route once a day for 7 days
- **THEN** the route's unique IPs for that week is 1

#### Scenario: Same visitor across batches
- **WHEN** one IP clicks a route 20 times and the clicks are stored in 20 separate batches
- **THEN** the route's unique IPs for that day is 1

#### Scenario: Large audience
- **WHEN** 100,000 distinct IPs click a route in one month
- **THEN** the reported unique IPs is between 98,000 and 102,000

### Requirement: Breakdowns keep every dimension value
A breakdown by browser and version, device and operating system, destination, country, traffic source, or variant SHALL report each value combination of its clicks separately, with that combination's own counts. Values SHALL NOT be merged into one another over time.

#### Scenario: Browser versions stay separate
- **WHEN** a route receives 30 clicks from Chrome 120 and 20 from Chrome 121 on the same day
- **THEN** the browser breakdown shows Chrome 120 with 30 clicks and Chrome 121 with 20 clicks, before and after storage merges

#### Scenario: Destinations stay separate
- **WHEN** a route sends 10 clicks to destination A and 5 to destination B on the same day
- **THEN** the destination breakdown shows A with 10 clicks and B with 5 clicks

#### Scenario: Sources stay separate
- **WHEN** a route receives 12 clicks from `news.example.com` and 8 from `blog.example.com` on the same day, stored in several batches
- **THEN** the source breakdown shows `news.example.com` with 12 clicks and `blog.example.com` with 8, before and after storage merges

### Requirement: Statistics filter by workspace, route and period
Every click statistic SHALL be for one workspace, and SHALL be filterable by one or more of its routes and by a date or time period. It SHALL include only clicks matching all given filters.

#### Scenario: Workspace filter
- **WHEN** statistics are requested for workspace W over a month
- **THEN** only clicks on routes of workspace W in that month are counted

#### Scenario: Several routes
- **WHEN** per-route statistics are requested for routes R1 and R2
- **THEN** each of R1 and R2 that has clicks in the period is returned with its own counts, and no other route is

### Requirement: Raw clicks are listed newest first
The click list SHALL return a route's or workspace's individual clicks ordered from newest to oldest, page by page. The time to list a workspace's newest clicks SHALL NOT grow in proportion to the number of clicks it has.

#### Scenario: Paging through clicks
- **WHEN** a workspace has 120 clicks and the list is requested 50 at a time
- **THEN** the first page holds the 50 newest clicks and the third page the 20 oldest

#### Scenario: Busy workspace
- **WHEN** the newest 100 clicks of the last 24 hours are listed for a workspace with 10 million clicks spread over 30 days
- **THEN** fewer than 1 million stored clicks are read to answer

#### Scenario: Busy workspace over 30 days
- **WHEN** the newest 100 clicks of the last 30 days are listed for that workspace, and more than 100 of them were made in the last 24 hours
- **THEN** fewer than 1 million stored clicks are read to answer

#### Scenario: Few recent clicks
- **WHEN** a workspace has 11 clicks in the last 30 days, 2 of them in the last 24 hours, and the last 30 days are listed
- **THEN** all 11 clicks are returned, newest first

### Requirement: Clicks can be found by click ID
Given the click ID that was added to a destination, the system SHALL find that click's workspace, route, time, dimensions, traffic source and variant for conversion attribution.

#### Scenario: Attribution lookup
- **WHEN** a conversion arrives carrying the click ID of a click made 3 days earlier
- **THEN** the click is found and its route, country, device, OS and browser are attributed to the conversion

#### Scenario: Variant attributed
- **WHEN** a conversion arrives carrying the click ID of a click that variant B served
- **THEN** the conversion is attributed to variant B of the click's route

### Requirement: Dimensions added later report their start
For a click dimension that began being recorded after clicks were already stored, statistics SHALL report the date recording began. A breakdown by that dimension SHALL count clicks made before that date as not recorded, never as one of the dimension's values.

#### Scenario: Older clicks in a source breakdown
- **WHEN** a breakdown by traffic source covers 40 clicks made before sources were recorded and 60 made after
- **THEN** it reports 40 clicks as not recorded and splits only the other 60 among sources

### Requirement: Country statistics ignore cities
Statistics by country SHALL count each country's clicks as one, whether or not a city is recorded for them. Recording cities SHALL NOT change a country's totals, its rank, or how many entries are returned for it.

#### Scenario: Several cities in one country
- **WHEN** a route has 30 clicks from Berlin, 12 from Munich, 8 from Germany without a city, and 40 from France
- **THEN** the geographic statistics have one entry for Germany with 50 clicks and one for France with 40, in that order

#### Scenario: Many cities
- **WHEN** a workspace has clicks from 150 German cities and 5 clicks from Portugal
- **THEN** Germany's entry has all its clicks, and Portugal's has 5

#### Scenario: Visitor seen in two cities
- **WHEN** one IP address has clicks recorded in Berlin and later in Munich on the same day
- **THEN** it counts as one unique IP for Germany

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

### Requirement: Raw click history is kept for 6 months
Individual clicks SHALL be kept for 6 months after they were made, and SHALL be deleted within two weeks after that. Aggregated statistics SHALL remain available after the raw clicks behind them are deleted.

#### Scenario: Clicks within the period
- **WHEN** a user lists a route's clicks from 5 months ago
- **THEN** those clicks are returned

#### Scenario: Clicks after the period
- **WHEN** a click was made 6 months and two weeks ago
- **THEN** it is no longer stored

#### Scenario: Old totals survive
- **WHEN** a route's raw clicks from 7 months ago have been deleted
- **THEN** its daily totals for that month are still reported
