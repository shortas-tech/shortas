# Spec Delta

## MODIFIED Requirements

### Requirement: Routes list across workspaces
The admin panel SHALL list routes from all workspaces with their short URL, main destination, status, block reason, workspace, owner and creation date. The list SHALL be filterable by status (active, blocked by safety check, blocked by administrator, suspended by plan), by owner and by domain, searchable by short URL or destination, and paginated. A route stopped only because its Owner is blocked SHALL be shown differently from a route an administrator blocked.

#### Scenario: Blocked routes only
- **WHEN** an administrator filters the routes list to routes blocked by a safety check
- **THEN** only those routes are listed, each with its threat type

#### Scenario: Routes of one user
- **WHEN** an administrator opens the routes list from a user's page
- **THEN** the list shows only routes in workspaces that user owns

#### Scenario: Paste a short URL
- **GIVEN** a route `spring` on the domain `go.acme.com`
- **WHEN** an administrator searches for `https://go.acme.com/Spring?utm_source=mail`
- **THEN** that route is listed

#### Scenario: Search by destination
- **WHEN** an administrator searches for `https://shop.example/sale?id=7`
- **THEN** the routes whose main destination contains that text are listed

#### Scenario: Filter by domain
- **WHEN** an administrator filters the routes list by the domain `go.acme.com`
- **THEN** only routes on that domain are listed

#### Scenario: Owner is blocked
- **GIVEN** a route that no administrator blocked, in a workspace whose Owner is blocked
- **WHEN** an administrator views it in the routes list
- **THEN** it is shown as stopped because its Owner is blocked, and it is still included when filtering by blocked by administrator

## ADDED Requirements

### Requirement: Plan and grant changes are confirmed
Before changing a user's plan, or setting or removing a grant, the admin panel SHALL ask for confirmation and show each effective value that will change, before and after. Nothing SHALL be stored until the administrator confirms. A reason SHALL NOT be required.

#### Scenario: Change a plan
- **GIVEN** a user on Pro with 1000 routes and no grants
- **WHEN** an administrator picks Free, which allows 50 routes
- **THEN** the panel shows `routes` going from 1000 to 50 and changes nothing until it is confirmed

#### Scenario: Cancel
- **WHEN** an administrator picks another plan and cancels
- **THEN** the user's plan is unchanged and the panel shows the current plan as selected

#### Scenario: A grant outweighs the plan
- **GIVEN** a user with a `routes` grant of 500
- **WHEN** an administrator picks a plan with a different `routes` value
- **THEN** `routes` is not shown as changing

#### Scenario: Remove a grant
- **GIVEN** a user whose plan allows 50 routes and who has a `routes` grant of 500
- **WHEN** an administrator chooses to remove that grant
- **THEN** the panel shows `routes` going from 500 to 50 and removes the grant only once confirmed

#### Scenario: Plan managed by billing
- **GIVEN** a user whose plan is set by a subscription
- **WHEN** an administrator picks another plan
- **THEN** the confirmation says that the next subscription event replaces it

### Requirement: Impact of blocking a user
The confirmation for blocking a user SHALL state how many routes and how many owned workspaces the block affects.

#### Scenario: Block an owner
- **GIVEN** a user who owns 2 workspaces with 40 routes in total
- **WHEN** an administrator starts blocking that user
- **THEN** the confirmation says that 40 routes in 2 workspaces will stop redirecting

### Requirement: Unblock is offered for every block it can lift
A route's page SHALL offer Unblock whenever the route has an administrator's block or a safety block, whatever else stops it. The confirmation SHALL say which blocks will be lifted and what will still stop the route. Unblock SHALL NOT be offered when the route has neither block.

#### Scenario: Safety block under a plan suspension
- **GIVEN** a route blocked by a safety check and suspended by plan
- **WHEN** an administrator starts unblocking it
- **THEN** the confirmation says the safety block will be lifted and the route will stay suspended by plan

#### Scenario: Route of a blocked Owner
- **GIVEN** a route an administrator blocked, whose Owner is also blocked
- **WHEN** an administrator starts unblocking it
- **THEN** the confirmation says the route stays stopped until its Owner is unblocked

#### Scenario: Only the Owner is blocked
- **GIVEN** a route with no block of its own, whose Owner is blocked
- **WHEN** an administrator opens it
- **THEN** no Unblock is offered, and the page links to the Owner

### Requirement: Tables are paged
Every table in the admin panel whose number of rows can grow SHALL be shown one page at a time, with controls for the next and previous page and the range of rows shown. The controls SHALL be hidden when all rows fit on one page. Changing a filter or search SHALL return to the first page. Tables with a fixed set of rows SHALL NOT be paged.

#### Scenario: Next and previous
- **GIVEN** 120 users and 50 users per page
- **WHEN** an administrator goes to the next page of the users list and then back
- **THEN** rows 51 to 100 replace the first 50, and going back shows rows 1 to 50 again

#### Scenario: Last page
- **WHEN** an administrator reaches the last page of a table
- **THEN** no further page is offered

#### Scenario: Filter from a later page
- **GIVEN** an administrator on the third page of the routes list
- **WHEN** they change the status filter
- **THEN** the first page of the filtered routes is shown

#### Scenario: Return from a detail page
- **GIVEN** an administrator who opened a user from the second page of the users list
- **WHEN** they go back in the browser
- **THEN** the second page is shown again

#### Scenario: Many owned workspaces
- **GIVEN** a user who owns 25 workspaces
- **WHEN** an administrator opens that user
- **THEN** the owned workspaces are shown one page at a time

### Requirement: Lists are readable on a phone
On a phone-sized screen, the users, routes, audit and entitlements tables SHALL show every value of a row without scrolling sideways, each value with its label.

#### Scenario: Routes on a phone
- **WHEN** an administrator opens the routes list on a screen 390 px wide
- **THEN** each route shows its short URL, destination, status, workspace, owner and creation date within the width of the screen
