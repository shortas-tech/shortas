# conversion-definitions Specification

## ADDED Requirements

### Requirement: Routes a conversion covers
A conversion SHALL cover every route in its workspace unless it has a route filter.

#### Scenario: New route
- **WHEN** a route is created in a workspace with an active unfiltered conversion
- **THEN** the route is covered without further setup

#### Scenario: Filtered conversion
- **WHEN** a conversion lists specific routes
- **THEN** only those routes are covered

## REMOVED Requirements

### Requirement: Route coverage
**Reason**: Every route belongs to a workspace now, so its scenario for a route without one can't happen.
**Migration**: "Routes a conversion covers" replaces it and keeps everything else.
