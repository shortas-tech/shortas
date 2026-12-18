# admin-panel Specification

## Purpose

Gives system administrators one place to see the general state of the service (users, plans, routes and their status) and to act on users and routes, separate from the customer dashboard.

## Requirements

### Requirement: Administrator-only access
The admin panel SHALL be a separate web app from the dashboard and SHALL be usable only by system administrators, meaning users with the realm role `admin`. Every admin API endpoint SHALL refuse callers without that role with forbidden. Being an Owner or Admin of a workspace SHALL NOT grant access.

#### Scenario: Administrator signs in
- **WHEN** a user with the realm role `admin` signs in to the admin panel
- **THEN** the overview is shown

#### Scenario: Ordinary user signs in
- **WHEN** a user without the realm role `admin` signs in to the admin panel
- **THEN** the panel shows that access is restricted to administrators and loads no data

#### Scenario: Workspace admin calls the admin API
- **WHEN** a user who is Admin of a workspace but has no realm role `admin` requests the admin users list
- **THEN** the request is refused with forbidden

### Requirement: Overview figures
The overview SHALL show the number of users in total, per plan and blocked; the number of workspaces and domains; and the number of routes in total and by status: active, blocked by a safety check, blocked by an administrator, and suspended by plan. Variants SHALL NOT be counted as separate routes. Figures SHALL be current to within one minute.

#### Scenario: Users per plan
- **GIVEN** 120 users on Free and 15 on Pro
- **WHEN** an administrator opens the overview
- **THEN** it shows 135 users, 120 on Free and 15 on Pro

#### Scenario: Route statuses
- **GIVEN** 1000 routes, of which 4 are blocked by a safety check, 2 by an administrator and 30 are suspended by plan
- **WHEN** an administrator opens the overview
- **THEN** it shows those counts and 964 active routes

#### Scenario: A route with several blocks
- **GIVEN** a route that is both blocked by a safety check and blocked by an administrator
- **WHEN** an administrator opens the overview
- **THEN** the route is counted once, as blocked by an administrator

### Requirement: Users list
The admin panel SHALL list all users with their email, name, plan, grants, sign-up date, number of owned workspaces, number of routes in those workspaces and blocked state. The list SHALL be searchable by email or name, filterable by plan and by blocked state, and paginated.

#### Scenario: Search by email
- **WHEN** an administrator searches for `acme.com`
- **THEN** only users whose email or name contains `acme.com` are listed

#### Scenario: Filter blocked users
- **WHEN** an administrator filters the list to blocked users
- **THEN** only blocked users are listed, each with the block reason and date

### Requirement: Plan and extra features from the panel
From a user's page an administrator SHALL be able to change the user's plan and to add, change or remove a grant for any entitlement key. The page SHALL show the user's effective value for each key and whether it comes from the plan or a grant. The same validation as the admin plans API SHALL apply.

#### Scenario: Grant an extra feature
- **GIVEN** a Free user without `conversions`
- **WHEN** an administrator grants `conversions` to that user
- **THEN** the user can use conversions on their next request and the page shows `conversions` as granted

#### Scenario: Remove a grant
- **WHEN** an administrator removes a user's `routes` grant
- **THEN** the user's `routes` limit returns to their plan's value

#### Scenario: Invalid grant
- **WHEN** an administrator sets a count on the flag key `mcp`
- **THEN** the change is refused, the key is named and nothing is stored

### Requirement: Routes list across workspaces
The admin panel SHALL list routes from all workspaces with their short URL, main destination, status, block reason, workspace, owner and creation date. The list SHALL be filterable by status (active, blocked by safety check, blocked by administrator, suspended by plan), by owner and by domain, searchable by short URL or destination, and paginated.

#### Scenario: Blocked routes only
- **WHEN** an administrator filters the routes list to routes blocked by a safety check
- **THEN** only those routes are listed, each with its threat type

#### Scenario: Routes of one user
- **WHEN** an administrator opens the routes list from a user's page
- **THEN** the list shows only routes in workspaces that user owns

### Requirement: Administrator actions require a reason
Blocking or unblocking a user or a route from the admin panel SHALL require the administrator to enter a reason, and the panel SHALL ask for confirmation before applying it.

#### Scenario: No reason given
- **WHEN** an administrator tries to block a route without entering a reason
- **THEN** the block is not applied and the panel asks for a reason
