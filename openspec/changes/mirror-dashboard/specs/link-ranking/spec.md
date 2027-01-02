# Spec Delta

## Purpose

Shows a workspace which routes bring in sales and which only get attention, by setting each route's clicks against its net revenue on the Dashboard.

## ADDED Requirements

### Requirement: Clicks and revenue face each other
When the workspace has conversions, the Dashboard SHALL show a ranking with one row per route: its name in the middle with its number of conversions, a bar for its clicks growing to the left and a bar for its net revenue growing to the right. Each bar SHALL show its amount and its share of the workspace's total for the period. Both sides SHALL use the same percentage scale.

#### Scenario: Many clicks, few sales
- **GIVEN** a workspace with 14,820 clicks and 11,420 EUR of net revenue, and a route with 7,410 clicks and 492 EUR
- **WHEN** a member opens the Dashboard
- **THEN** that route's row shows 7,410 clicks with 50% on the left and €492 with 4% on the right

### Requirement: The ranking considers every route
The ranking SHALL show the first 10 routes of the whole workspace in the chosen order, and a link to all routes. It SHALL offer sorting by net revenue (the default), clicks, conversions and revenue per click, highest first. The current order SHALL be marked by more than colour and announced.

#### Scenario: Few clicks, high revenue
- **GIVEN** a workspace with 200 routes, where the route with the most revenue is 150th by clicks
- **WHEN** a member opens the Dashboard
- **THEN** that route is the first row

#### Scenario: Sort by clicks
- **WHEN** the member sorts by clicks
- **THEN** the 10 most clicked routes are shown, including those without revenue

### Requirement: Revenue is counted on the day of the sale
Conversions and net revenue in the ranking SHALL be counted on the day of the conversion, like the workspace's totals. The amounts of all routes and of sales without a route SHALL add up to the workspace's net revenue for the period.

#### Scenario: Click before the period
- **GIVEN** a click on 28 February that led to a 49 EUR sale on 3 March
- **WHEN** a member views 1 to 30 March
- **THEN** the route's revenue includes the 49 EUR

### Requirement: Sales without a click are shown
When the period has conversions that could not be credited to a route, the ranking SHALL show their number and net revenue in one line below the routes, named as not linked to a click. The line SHALL NOT be sorted with the routes.

#### Scenario: Unattributed sale
- **GIVEN** 11,420 EUR of net revenue, of which 600 EUR has no matching click
- **WHEN** a member opens the Dashboard
- **THEN** a line below the routes says that 600 EUR is not linked to a click

#### Scenario: Everything credited
- **WHEN** every conversion of the period is credited to a route
- **THEN** the line is not shown

### Requirement: One currency at a time
The ranking SHALL show the revenue of one currency. When the period has revenue in several, the Dashboard SHALL offer a choice, starting with the one with the most conversions. The choice SHALL apply to every revenue figure and chart on the page.

#### Scenario: Two currencies
- **GIVEN** a period with 80 conversions in EUR and 20 in USD
- **WHEN** a member opens the Dashboard
- **THEN** revenue is shown in EUR with a control to choose USD, and no amount adds the two

### Requirement: Revenue per click uses trackable clicks
Revenue per click in the ranking SHALL be the net revenue of the period's clicks divided by the route's trackable clicks, as in conversion analytics. A route without trackable clicks SHALL show it as unavailable and come last in that order.

#### Scenario: Tracking started during the period
- **GIVEN** a route with 1,000 clicks, of which 400 were trackable, and those 400 brought in 200 EUR
- **WHEN** a member sorts by revenue per click
- **THEN** the route shows €0.50, not €0.20

### Requirement: Clicks alone without conversions
When the workspace has no conversions, the ranking SHALL show each route's clicks and share of clicks across its full width, sorted by clicks. The Dashboard SHALL NOT show revenue or conversions as zero, a dash or an invented amount.

#### Scenario: Free plan
- **GIVEN** a workspace without conversions whose Owner is on the Free plan
- **WHEN** a member opens the Dashboard
- **THEN** the ranking shows clicks across its full width, and nothing on the page shows €0

### Requirement: Invitation on a plan without conversion tracking
When the Owner's plan lacks conversions and the workspace has none, the Dashboard SHALL show one invitation below the ranking. It SHALL say that conversion tracking is not included in the plan and which plan includes it at what price, and MAY show an example marked "Example". It SHALL NOT say that past clicks will be counted.

#### Scenario: Owner
- **WHEN** the Owner opens the Dashboard
- **THEN** the invitation offers "Upgrade your plan", which opens the plan in Settings

#### Scenario: Another member
- **WHEN** an Admin who is not the Owner opens the Dashboard
- **THEN** the invitation says that only the workspace Owner can upgrade, and offers no link to the Admin's own plan

#### Scenario: One route leads
- **GIVEN** a route with half of the period's clicks
- **WHEN** the invitation is shown
- **THEN** it names that route and its share, and says that clicks alone do not show whether it sells

### Requirement: First steps on a plan with conversion tracking
When the Owner's plan includes conversions and the workspace has none, members who can manage conversions SHALL see three steps below the ranking: create a conversion, add the script or send events from a server, and see sales beside clicks. It SHALL say that conversions count from then on. Other members SHALL see no invitation.

#### Scenario: New Pro customer
- **WHEN** an Owner on Pro without conversions opens the Dashboard
- **THEN** the steps are shown with "Create a conversion", and no price

#### Scenario: Member role
- **WHEN** a user with the Member role opens the same Dashboard
- **THEN** no invitation is shown

### Requirement: The invitation can be hidden
Both invitations SHALL offer Hide. A hidden invitation SHALL stay hidden for that workspace on that device.

#### Scenario: Come back later
- **GIVEN** the Owner has hidden the invitation
- **WHEN** they open the Dashboard the next day on the same device
- **THEN** the invitation is not shown

### Requirement: The ranking works on phones and by keyboard
Where the two sides do not fit, each route SHALL show its name with two named bars below it, clicks and revenue. Each route's name SHALL be a link to its analytics, shown on one line with its path never cut off, unless the path alone is wider than the row. Sorting SHALL work with the keyboard.

#### Scenario: Phone
- **WHEN** a member opens the Dashboard on a 360px-wide viewport
- **THEN** each route shows its path, a clicks bar and a revenue bar with their amounts, and the page does not scroll sideways

#### Scenario: Same path on two domains
- **GIVEN** `sale` of `go.acme.com` and `sale` of `links.acme.com`
- **WHEN** both are in the ranking
- **THEN** their names include the domain, so they can be told apart

### Requirement: Ranking that fails to load
When the ranking cannot be loaded, its section SHALL say so and offer a retry, and the rest of the Dashboard SHALL stay usable. It SHALL NOT show clicks as if there were no revenue.

#### Scenario: Statistics unavailable
- **WHEN** the request for the ranking fails
- **THEN** the section says the ranking could not be loaded and offers Retry, and the key figures stay shown
