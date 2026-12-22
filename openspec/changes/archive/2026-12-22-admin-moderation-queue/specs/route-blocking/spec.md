# Spec Delta

## MODIFIED Requirements

### Requirement: Administrator unblocks a route
Unblocking a route SHALL lift both an administrator's block and a safety block on it. The route SHALL then redirect unless it is suspended by plan or its owner is blocked. Unblocking SHALL NOT exempt the route from later safety checks, except that the threats an administrator approved by lifting a safety block SHALL NOT block it again.

#### Scenario: Unblock a route that is still suspended by plan
- **GIVEN** a route blocked by an administrator and suspended by plan
- **WHEN** an administrator unblocks it
- **THEN** it still does not redirect, and shows as suspended by plan

#### Scenario: Destination still unsafe
- **GIVEN** an administrator lifted a route's safety block, approving its flagged destination
- **WHEN** the route's next regular safety check finds the same threat at the same address
- **THEN** the route keeps redirecting

#### Scenario: Only an administrator's block lifted
- **GIVEN** a route blocked by an administrator that has no safety block, whose destination was since added to the threat list
- **WHEN** an administrator unblocks it and the next regular safety check runs
- **THEN** the route is blocked by the safety check
