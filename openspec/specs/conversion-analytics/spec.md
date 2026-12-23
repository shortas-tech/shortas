# conversion-analytics Specification

## Purpose

Shows workspace members how well their links convert, what they earn and where visitors drop off, using consistently defined figures.

## Requirements

### Requirement: Access to statistics
Conversion statistics SHALL be available only to members of the conversion's workspace.

#### Scenario: Non-member
- **WHEN** a user outside the workspace requests statistics
- **THEN** the request is refused

### Requirement: Key figures
The system SHALL report conversions, conversion rate, net revenue, average value and revenue per trackable click, each compared with the preceding period of equal length.

#### Scenario: Period with data
- **WHEN** a member selects the last 30 days
- **THEN** each figure is shown with its change from the 30 days before

#### Scenario: No earlier data
- **WHEN** the preceding period has no data
- **THEN** no percentage change is shown

### Requirement: Conversion rate
The rate SHALL be distinct converting clicks divided by trackable clicks made in the selected period on covered routes, assigning conversions to the date of the click.

#### Scenario: Late conversion
- **WHEN** a click on Monday converts on Friday
- **THEN** it raises Monday's rate

#### Scenario: Repeat purchases
- **WHEN** one click converts three times
- **THEN** it counts once in the rate and three times in conversions when every conversion counts

#### Scenario: No trackable clicks
- **WHEN** there are none in the period
- **THEN** the rate is shown as unavailable, not zero

### Requirement: Incomplete dates
Click dates SHALL be marked incomplete while they are more recent than the conversion's typical time to convert, measured as the 90th percentile from click to final step and never less than 72 hours. When there is too little history to measure it, the attribution window SHALL be used instead.

#### Scenario: Fast converters
- **WHEN** 90% of conversions arrive within 2 days of the click and the window is 30 days
- **THEN** only the last 3 days are marked incomplete, the 72-hour minimum applying

#### Scenario: Slow converters
- **WHEN** 90% of conversions arrive within 10 days of the click
- **THEN** the last 10 days are marked incomplete

#### Scenario: New conversion
- **WHEN** there is too little history to measure the time to convert
- **THEN** dates within the attribution window are marked incomplete

### Requirement: Funnel
The funnel SHALL start with trackable clicks on covered routes, then count a click at a step when it fired that step or any later one, counting each click once per step.

#### Scenario: Clicks as the first stage
- **WHEN** 1000 trackable clicks lead to 420 clicks reaching step 1
- **THEN** the funnel shows 1000 clicks, then 420 at step 1 with 42% completion

#### Scenario: Skipped step
- **WHEN** a click fires the final step but not the first
- **THEN** it is counted at both, and shown as inferred at the first

#### Scenario: Drop-off
- **WHEN** 100 clicks reach step 1 and 40 reach step 2
- **THEN** the step 2 completion is 40% and drop-off 60%

### Requirement: Time between steps
The funnel SHALL show, for each step, the median time from the previous stage, using each click's first event at each step. Clicks inferred at a step SHALL be left out of the timings that involve that step.

#### Scenario: Median shown
- **WHEN** clicks take 1, 2 and 5 hours from cart to purchase
- **THEN** the purchase step shows a median of 2 hours

#### Scenario: Skipped step
- **WHEN** a click goes from view straight to purchase
- **THEN** it counts in neither the cart timing nor the purchase timing

#### Scenario: Repeat events
- **WHEN** a click fires the cart step twice
- **THEN** its first cart event is used

### Requirement: Segments
The view SHALL let a member filter every figure by route, country, device and browser, applying the filter to clicks and conversions alike.

#### Scenario: Country filter
- **WHEN** a member filters by Germany
- **THEN** the key figures, trends, funnel and breakdowns count only clicks from Germany and their conversions

#### Scenario: Unattributed events with a filter
- **WHEN** a filter is applied
- **THEN** the unattributed count is hidden, because those events cannot be segmented

#### Scenario: Filters collapsed
- **WHEN** a member opens the view, at any screen width
- **THEN** the filters are hidden behind a "Filters" button at the right end of the toolbar that shows how many filters are active

#### Scenario: Filters popover
- **WHEN** a member clicks the Filters button
- **THEN** the filters open in a panel anchored under the button, aligned to its right edge, over the page without moving its content

#### Scenario: Filters apply at once
- **WHEN** a member picks a value in the open filters panel
- **THEN** the figures update and the panel stays open

#### Scenario: Closing the filters
- **WHEN** a member clicks outside the panel, presses Escape or clicks the Filters button again
- **THEN** the panel closes and the chosen filters stay applied

#### Scenario: Clearing filters
- **WHEN** at least one filter is active and the member clicks Clear in the panel
- **THEN** every filter is removed

#### Scenario: Narrow screens
- **WHEN** the view is narrower than a phone breakpoint and the filters are open
- **THEN** the panel spans the width of the page below the toolbar

### Requirement: Analytics controls
The view's currency choice and filters SHALL use the dashboard's standard dropdown control, and the period SHALL be chosen with the same button group as the dashboard's other analytics pages.

#### Scenario: Filter dropdown
- **WHEN** a member opens the Country filter
- **THEN** it shows "All countries" and each country with data in the period, with a check on the selected one

#### Scenario: Searching a filter
- **WHEN** a member opens the Country, Device or Browser filter and types part of a choice
- **THEN** only the matching choices remain, Enter picks the first of them, and the search is empty the next time the filter opens

#### Scenario: Searching routes
- **WHEN** a member types part of a route's link or destination in the Route filter
- **THEN** the matching routes are found among all of the workspace's routes, or among the conversion's own routes when it lists them, not only those already loaded

#### Scenario: Route names
- **WHEN** the workspace has more than 100 routes
- **THEN** every route on the view and in the Route filter is shown by its link, not by its ID

#### Scenario: No match
- **WHEN** the search matches no choice
- **THEN** the filter says there are no matches

#### Scenario: Currency dropdown
- **WHEN** the period has revenue in more than one currency
- **THEN** a currency dropdown appears in the toolbar, outside the filters panel

### Requirement: Currencies
Revenue SHALL NOT be added across currencies.

#### Scenario: Two currencies
- **WHEN** a period has revenue in EUR and USD
- **THEN** each is reported separately

### Requirement: Refund dates
A valid refund SHALL reduce revenue on the date of the conversion it refunds, not the date of the refund.

#### Scenario: Refund in a later month
- **WHEN** a 49 purchase on 3 March is refunded 20 on 10 April
- **THEN** March net revenue is 29 and April is unchanged

#### Scenario: Refund of an unattributed conversion
- **WHEN** the refunded conversion is unattributed
- **THEN** it reduces total net revenue but no route's revenue

### Requirement: Attributed figures
Rate, funnel and breakdowns SHALL include attributed events only, and the number of unattributed events SHALL be shown separately. Test and rejected events SHALL be excluded.

#### Scenario: Unattributed conversion
- **WHEN** a conversion has no matching click
- **THEN** it is not credited to any route and appears in the unattributed count

### Requirement: Trends
The view SHALL show conversions, rate and revenue over time without plotting different units on one pair of axes.

#### Scenario: Day without data
- **WHEN** a day has no conversions
- **THEN** it is shown as zero conversions

#### Scenario: Incomplete dates in the rate chart
- **WHEN** the period includes incomplete dates
- **THEN** the rate line is drawn differently over them and the chart says why

### Requirement: Breakdowns
The view SHALL show time to convert, top routes, countries, devices, browsers and browser versus server source.

#### Scenario: Sort routes
- **WHEN** a member sorts routes by revenue
- **THEN** routes are ordered by revenue in the selected currency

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

### Requirement: Readable on phones
Conversion views SHALL fit a 360px viewport without horizontal page scrolling, and charts SHALL convey values without relying on color alone.

#### Scenario: Phone
- **WHEN** the analytics view opens at 360px
- **THEN** all charts and controls fit the page width

### Requirement: Leading conversion figures
Conversion analytics SHALL give Conversions and Net revenue more prominence than Conversion rate, Average value and Revenue per click, and SHALL show all of them before the trends.

#### Scenario: Open a conversion
- **WHEN** a member opens the analytics of a conversion with revenue
- **THEN** Conversions and Net revenue are the largest figures, and all five come before the trends

### Requirement: Trends share one section
The conversions, conversion rate and net revenue trends SHALL be shown together in one section as separate plots over the same dates, each with its own scale.

#### Scenario: Compare trends
- **WHEN** a member looks at the trends for 30 days
- **THEN** three plots cover the same 30 days, and each axis shows one unit
