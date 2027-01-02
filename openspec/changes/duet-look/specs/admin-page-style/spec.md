# Spec Delta

## MODIFIED Requirements

### Requirement: Colour carries a meaning
Admin pages SHALL use red only for a bad status, an error or a destructive action, and SHALL always pair it with a word. They SHALL use green only for revenue. A good status SHALL have the normal text colour. A count SHALL NOT be red merely because it is not zero.

#### Scenario: Blocked users
- **WHEN** the overview shows 2 blocked users
- **THEN** the number has the normal text colour

#### Scenario: Active route
- **WHEN** an administrator sees an active route in a list
- **THEN** the word "Active" has the normal text colour
