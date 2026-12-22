# route-safety Specification

## Purpose
Protects visitors from dangerous links by checking where routes lead against a threat list, blocking the unsafe ones, and never treating a check that couldn't be completed as a pass.

## Requirements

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

### Requirement: Every web destination is checked
The system SHALL check the main destination and the destination of every condition of a route when it is an `http` or `https` address. Other destinations, such as app links, SHALL be skipped and SHALL NOT keep the route's other destinations from being checked.

#### Scenario: Unsafe conditional destination
- **GIVEN** a route with a safe main destination and a condition that leads to an address on the threat list
- **WHEN** the route is checked
- **THEN** the whole route is blocked

#### Scenario: Only conditional destinations
- **GIVEN** a route with no main destination and one condition that leads to an address on the threat list
- **WHEN** the route is checked
- **THEN** the route is blocked

#### Scenario: App link next to a web address
- **GIVEN** a route whose main destination is `myapp://open` and whose condition leads to an `https` address on the threat list
- **WHEN** the route is checked
- **THEN** the route is blocked

### Requirement: Destinations have a scheme
The system SHALL refuse to save a new destination that has no scheme, whether it is the main destination or a condition's, because it could lead to another site without being checked. A destination that a route already had SHALL NOT keep other changes to that route from being saved.

#### Scenario: Destination without a scheme
- **WHEN** a user creates a route to `//example.org/x`, or changes a destination to it
- **THEN** nothing is saved and the user is asked for a full address

#### Scenario: App link
- **WHEN** a user creates a route to `myapp://open`
- **THEN** the route is saved

### Requirement: Checks follow destination changes
The system SHALL check a route soon after it is created and soon after any of its destinations is added, changed or removed, without waiting for its next regular check. A new or changed route SHALL keep redirecting while it waits for that check.

#### Scenario: New route
- **GIVEN** Safe Browsing is working and no other routes are waiting for a check
- **WHEN** a user creates a route to an address on the threat list
- **THEN** the route works at first and is blocked within 10 minutes

#### Scenario: Only a condition changes
- **GIVEN** an active route that passed its last check
- **WHEN** a user changes only the destination of one condition to an address on the threat list
- **THEN** the route is blocked within 10 minutes

#### Scenario: Last destination removed
- **WHEN** a route is changed so that it has no destinations
- **THEN** its former destinations are no longer checked

### Requirement: Regular re-checks
The system SHALL check each active route again every 24 hours and each blocked route every hour by default. A blocked route that passes a later check SHALL stay blocked until a system administrator unblocks it.

#### Scenario: Destination becomes unsafe
- **GIVEN** an active route that passed its last check
- **WHEN** its destination is added to the threat list and the route's next regular check runs
- **THEN** the route is blocked

#### Scenario: Blocked route becomes safe
- **GIVEN** a blocked route whose destination has left the threat list
- **WHEN** the route is checked again
- **THEN** it stays blocked

#### Scenario: Owner cannot lift a safety block
- **GIVEN** a route blocked by a safety check
- **WHEN** its owner tries to unblock it
- **THEN** the route stays blocked until a system administrator unblocks it

### Requirement: An incomplete check is not a pass
When a destination can't be looked up, the system SHALL NOT record the route as having passed, and SHALL check it again within 10 minutes by default. The route SHALL keep its current status meanwhile. If another of its destinations is found unsafe, the route SHALL still be blocked.

#### Scenario: Lookup fails
- **GIVEN** an active route that is due for a check
- **WHEN** the lookup of its destination fails
- **THEN** the route stays active, isn't recorded as having passed, and is checked again within 10 minutes

#### Scenario: One lookup fails and another finds a threat
- **GIVEN** a route with two destinations
- **WHEN** the lookup of the first fails and the second is on the threat list
- **THEN** the route is blocked

#### Scenario: Failing route doesn't hold up others
- **GIVEN** a route whose lookup always fails and other routes that are due
- **WHEN** a round of checks runs
- **THEN** the other routes are checked in that round

### Requirement: Threat lists are confirmed before use
Before each round of checks, and before a check requested by hand, the system SHALL confirm that a known test address is reported as a threat. If it isn't, the system SHALL check no routes, leave their statuses and due times unchanged, and log an error that says Safe Browsing isn't ready.

#### Scenario: Missing or invalid API key
- **GIVEN** Safe Browsing runs with an invalid API key and has no threat lists
- **WHEN** a round of checks is due
- **THEN** no route is recorded as having passed, and an error says Safe Browsing isn't ready

#### Scenario: Lists become available
- **GIVEN** rounds were skipped because the lists were still downloading
- **WHEN** the lists are ready and the next round runs
- **THEN** the routes that were due are checked in order, without anyone stepping in

### Requirement: Checks requested by hand report when they can't run
A check requested by hand for one route SHALL return the route's status after the check. When Safe Browsing isn't ready or a lookup fails without another destination being unsafe, it SHALL return a "service unavailable" error instead of reporting the route as checked.

#### Scenario: Safe Browsing not ready
- **WHEN** an operator requests a check for a route while Safe Browsing isn't ready
- **THEN** the response is a "service unavailable" error and the route isn't recorded as having passed

#### Scenario: Unsafe route
- **WHEN** an operator requests a check for a route with an unsafe destination
- **THEN** the response shows the route as blocked

### Requirement: Registration survives outages
The system SHALL keep trying to register a route for checks, and to remove a deleted route from them, until that succeeds. A route that is deleted before it could be registered SHALL NOT be retried.

#### Scenario: Checking service down during creation
- **GIVEN** the checking service is down for an hour
- **WHEN** a user creates a route in that time and the service comes back
- **THEN** the route is registered and checked without anyone stepping in

#### Scenario: Route deleted during the outage
- **GIVEN** a route waiting to be registered while the checking service is down
- **WHEN** the route is deleted and the service comes back
- **THEN** the route isn't checked, and registering it isn't tried again

### Requirement: Existing routes are covered
When this capability is first deployed, the system SHALL register every existing route that has a destination, including those whose earlier registration failed. This SHALL NOT change the status of any route by itself.

#### Scenario: Route that was never registered
- **GIVEN** an existing route to an address on the threat list whose registration failed earlier
- **WHEN** the new version is deployed and Safe Browsing is ready
- **THEN** the route is checked and blocked

#### Scenario: Blocked route
- **GIVEN** an existing route blocked by an earlier check
- **WHEN** the new version is deployed
- **THEN** the route stays blocked

### Requirement: Threat lists survive redeployment
In the provided Docker Compose setups, recreating the Safe Browsing container SHALL keep the threat lists it has downloaded, and its health status SHALL be healthy only while it answers requests.

#### Scenario: Container recreated
- **GIVEN** Safe Browsing has finished downloading its lists
- **WHEN** its container is recreated
- **THEN** it starts from the lists it already had instead of downloading them in full

#### Scenario: Health status
- **WHEN** the service has finished starting and answers requests
- **THEN** its container is reported as healthy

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
