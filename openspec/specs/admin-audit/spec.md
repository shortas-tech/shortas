# admin-audit Specification

## Purpose

Keeps a permanent record of every change a system administrator makes, so any action on a user, route or plan can be traced to who did it, when and why.

## Requirements

### Requirement: Administrator changes are recorded
Every change made through the admin API SHALL be recorded: creating, editing or deleting a plan; changing a user's plan; setting or removing a grant; blocking or unblocking a user or a route; keeping a safety block or allowing a route. Each entry SHALL hold the administrator, the action, the target, the values before and after, the reason when one was given, and the time. A change SHALL NOT be applied unless its entry is stored with it.

#### Scenario: Grant recorded
- **WHEN** an administrator raises a user's `routes` grant from 50 to 500
- **THEN** an entry records that administrator, "set grant", the user, `routes` 50 before and 500 after, and the time

#### Scenario: Recording fails
- **WHEN** the audit entry for blocking a route cannot be stored
- **THEN** the route is not blocked and the administrator sees an error

#### Scenario: Flagged route allowed
- **WHEN** an administrator allows a route whose destination is flagged as malware
- **THEN** an entry records that administrator, the route, the address and threat that were approved, the reason and the time

#### Scenario: Block kept
- **WHEN** an administrator keeps a safety block
- **THEN** an entry records it with the addresses and threats that were reviewed, although the route's status didn't change

### Requirement: Audit entries cannot be changed
Audit entries SHALL NOT be edited or deleted through the API or the admin panel.

#### Scenario: No delete
- **WHEN** an administrator views an audit entry
- **THEN** the panel offers no way to edit or delete it, and the API has no endpoint that does

### Requirement: Reading the audit log
The admin panel SHALL list audit entries newest first, filterable by administrator, action, target and date range, and paginated. A user's page and a route's page SHALL show the entries about that user or route.

#### Scenario: History of a route
- **GIVEN** a route that was blocked and later unblocked by administrators
- **WHEN** an administrator opens that route in the admin panel
- **THEN** both entries are shown with their reasons, newest first

#### Scenario: Filter by administrator
- **WHEN** an administrator filters the audit log by another administrator
- **THEN** only that administrator's entries are listed

### Requirement: Audit entries are readable
The admin panel SHALL show each audit entry's target by name: a user's email, a route's short URL or a plan's name. It SHALL describe the change in words, listing only the values that changed. When a target no longer exists and its name is not recorded, its ID SHALL be shown.

#### Scenario: Route entry
- **WHEN** an administrator views the entry for blocking the route `https://go.acme.com/spring`
- **THEN** its target reads `https://go.acme.com/spring` and links to that route

#### Scenario: Plan change
- **GIVEN** an entry for moving a user from Free to Pro
- **WHEN** an administrator views it
- **THEN** the change reads as Free to Pro, not as plan IDs

#### Scenario: First grant
- **GIVEN** a user without a `routes` grant
- **WHEN** an administrator grants 500 `routes` and views the entry
- **THEN** the change says that `routes` was not granted before

#### Scenario: Deleted route
- **GIVEN** an entry about a route that has since been deleted
- **WHEN** an administrator views it
- **THEN** the route's ID is shown and it does not link to a route page

#### Scenario: Deleted plan
- **GIVEN** an entry for deleting the plan Pro
- **WHEN** an administrator views it
- **THEN** its target reads Pro

### Requirement: Whole history of a user or route
A user's page and a route's page SHALL let the administrator read every entry about that user or route, not only the newest page of them. A count SHALL NOT be shown as the total while more entries remain.

#### Scenario: Long history
- **GIVEN** a user with more entries than fit on one page
- **WHEN** an administrator opens that user and goes to the next page of the history
- **THEN** the older entries are shown, until none remain
