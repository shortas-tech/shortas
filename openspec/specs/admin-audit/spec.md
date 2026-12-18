# admin-audit Specification

## Purpose

Keeps a permanent record of every change a system administrator makes, so any action on a user, route or plan can be traced to who did it, when and why.

## Requirements

### Requirement: Administrator changes are recorded
Every change made through the admin API SHALL be recorded: creating, editing or deleting a plan; changing a user's plan; setting or removing a grant; blocking or unblocking a user or a route. Each entry SHALL hold the administrator, the action, the target, the values before and after, the reason when one was given, and the time. A change SHALL NOT be applied unless its entry is stored with it.

#### Scenario: Grant recorded
- **WHEN** an administrator raises a user's `routes` grant from 50 to 500
- **THEN** an entry records that administrator, "set grant", the user, `routes` 50 before and 500 after, and the time

#### Scenario: Recording fails
- **WHEN** the audit entry for blocking a route cannot be stored
- **THEN** the route is not blocked and the administrator sees an error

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
