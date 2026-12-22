# Spec Delta

## ADDED Requirements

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
