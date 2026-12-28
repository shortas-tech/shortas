# api-format Specification

## Purpose
Defines how requests and answers of the HTTP APIs are written, so that a name learned in one place is right everywhere and a wrong name never goes unnoticed. It covers the dashboard's API, the administration API and the public API.

## Requirements

### Requirement: Names in snake_case
Fields of JSON requests and answers, and query parameters, SHALL be written in snake_case. Words in URL paths SHALL be separated by hyphens. Keys that are data, such as currencies, dates or names chosen by a customer, SHALL be returned unchanged.

#### Scenario: Reading a route
- **WHEN** the dashboard reads a route
- **THEN** its fields are named like `dest_format`, `domain_id` and `suspended_by_plan`

#### Scenario: Public API
- **WHEN** a program lists routes with `page_size=50`
- **THEN** it receives at most 50 routes with fields such as `short_url`, and `page_size` in `pagination`

#### Scenario: Rules in the public API
- **WHEN** a program creates a route with a rule for `days_of_week`
- **THEN** the rule is stored, and an error about it names the field `days_of_week`

#### Scenario: Keys that are data
- **WHEN** revenue is returned per currency
- **THEN** the keys are the currency codes, such as `EUR`

### Requirement: Errors name fields as they are sent
An error about a field or parameter SHALL name it exactly as the request has to write it.

#### Scenario: Invalid attribution window
- **WHEN** a conversion is saved with an attribution window of 0 days
- **THEN** the answer is 400 and its details name `window_days`

### Requirement: Unknown fields are refused
A JSON request with a field the request doesn't know SHALL be refused with 400 naming the field, and nothing SHALL change. This SHALL include fields inside nested objects.

#### Scenario: Old name
- **WHEN** a route is created with `destFormat`
- **THEN** the answer is 400 naming `destFormat`, and no route is created

#### Scenario: Field that can only be read
- **WHEN** a route is updated with `admin_blocked`
- **THEN** the answer is 400 and the route is unchanged

### Requirement: Unknown query parameters are refused
A request with a query parameter it doesn't know SHALL be refused with 400 naming the parameter and the known ones.

#### Scenario: Misspelled workspace filter
- **WHEN** an administrator lists routes with `workspaceId` instead of `workspace_id`
- **THEN** the answer is 400 naming `workspaceId`, and no routes of other workspaces are returned

#### Scenario: Workspace as a parameter
- **WHEN** a workspace's statistics are requested with an additional `workspace_id` parameter
- **THEN** the answer is 400 naming `workspace_id`, because the path already names the workspace

### Requirement: Periods
Every request for a period SHALL take it as `from` and `to`. A value that can't be read as the date or time the request expects SHALL be refused with 400 naming the parameter.

#### Scenario: Daily statistics
- **WHEN** daily statistics are requested with `from=2026-12-01` and `to=2026-12-07`
- **THEN** the answer covers these seven days, both included

#### Scenario: Hourly statistics
- **WHEN** hourly statistics are requested with times in `from` and `to`
- **THEN** the answer covers the hours between them

#### Scenario: Unreadable date
- **WHEN** statistics are requested with `from=01.12.2026`
- **THEN** the answer is 400 naming `from`, instead of statistics for all time
