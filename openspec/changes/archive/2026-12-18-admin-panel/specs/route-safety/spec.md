# Spec Delta

## MODIFIED Requirements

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
