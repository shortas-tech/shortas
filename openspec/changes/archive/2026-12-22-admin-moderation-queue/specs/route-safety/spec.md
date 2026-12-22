# Spec Delta

## ADDED Requirements

### Requirement: Approvals are narrow
An administrator's approval SHALL cover one route, and only the addresses and threat types that were reviewed. Any other threat found on that route SHALL block it. An approval SHALL NOT apply to other routes with the same destination, and SHALL end when an administrator blocks the route.

#### Scenario: Destination changed
- **GIVEN** a route with an approved destination
- **WHEN** its owner changes the destination to another address on the threat list
- **THEN** the route is blocked by its next check

#### Scenario: Another threat type
- **GIVEN** a destination approved although it is listed as unwanted software
- **WHEN** a check finds it listed as malware
- **THEN** the route is blocked

#### Scenario: Second destination flagged
- **GIVEN** a route with one approved destination
- **WHEN** a condition's destination is added to the threat list too
- **THEN** the route is blocked

#### Scenario: Same address on another route
- **GIVEN** an address approved for one route
- **WHEN** another route to that address is checked
- **THEN** the other route is blocked

#### Scenario: Administrator blocks an allowed route
- **GIVEN** a route with an approval that an administrator then blocked
- **WHEN** an administrator unblocks it and the next check finds the same threat
- **THEN** the route is blocked and waits for review

### Requirement: Check results are complete
The result of a check SHALL name every destination found unsafe with each of its threat types, not only the first. A completed check that finds no threat SHALL be reported too, so that administrators learn when a blocked route's destination is safe again. A result about destinations the route no longer has SHALL NOT change the route.

#### Scenario: Two unsafe destinations
- **GIVEN** a route whose main destination and one condition's destination are both on the threat list
- **WHEN** the route is checked
- **THEN** both addresses are recorded with their threat types

#### Scenario: Owner replaced the unsafe destination
- **GIVEN** a blocked route whose owner changed its destination to a safe address
- **WHEN** the route is checked
- **THEN** it stays blocked and is recorded as no longer flagged

#### Scenario: Late result
- **GIVEN** a result that flags an address the route had before its destination was changed
- **WHEN** the result arrives after the change
- **THEN** the route's status stays as it is

## MODIFIED Requirements

### Requirement: Unsafe routes are blocked
The system SHALL block a route when any of its checked destinations is on the threat list, unless an administrator approved each threat found for that route. The block SHALL record the threat type as its reason, stop the route from redirecting, and show in the dashboard.

#### Scenario: Unsafe main destination
- **GIVEN** an active route whose destination is on the threat list as malware
- **WHEN** the route is checked
- **THEN** the route is blocked with a reason naming malware, and visitors are no longer redirected to the destination

#### Scenario: Safe destinations
- **GIVEN** an active route none of whose destinations is on the threat list
- **WHEN** the route is checked
- **THEN** the route stays active

#### Scenario: Approved destination
- **GIVEN** a route whose destination an administrator approved although it is listed as malware
- **WHEN** the route is checked and the destination is still listed as malware
- **THEN** the route stays active
