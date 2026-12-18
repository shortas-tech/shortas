# Spec Delta

## MODIFIED Requirements

### Requirement: Plan suspension is separate from user state
Suspending or restoring a resource because of the plan SHALL NOT change any state the user set. Restoring SHALL return the resource to the state it had before suspension.

#### Scenario: Paused conversion stays paused
- **WHEN** a user pauses a conversion, loses the `conversions` entitlement and later regains it
- **THEN** the conversion is still paused

#### Scenario: Route unblock does not bypass suspension
- **WHEN** a system administrator unblocks a route on a plan-suspended domain
- **THEN** the route still does not redirect until the domain is restored

### Requirement: Suspended routes
A plan-suspended route SHALL be served as blocked and SHALL stay visible, editable and deletable, marked as suspended by plan. A system administrator unblocking it SHALL NOT make it redirect until the plan restores it, and restoring it SHALL keep any block a safety check or a system administrator set.

#### Scenario: Downgrade over the route limit
- **WHEN** an owner with 80 routes moves to a plan allowing 50
- **THEN** the 30 newest routes stop redirecting and show as suspended by plan

#### Scenario: Restored route keeps a safety block
- **WHEN** a route blocked by a safety check is plan-suspended and later restored
- **THEN** the route is still blocked for the safety reason

#### Scenario: Swap a route
- **WHEN** an owner swaps a suspended route with an active route
- **THEN** the suspended route redirects again and the active route is suspended in its place

#### Scenario: Restored route keeps an administrator block
- **WHEN** a route blocked by a system administrator is plan-suspended and later restored
- **THEN** the route is still blocked by the administrator
