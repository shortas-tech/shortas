# Spec Delta

## MODIFIED Requirements

### Requirement: Administrator changes are recorded
Every change made through the admin API SHALL be recorded: creating, editing or deleting a plan; changing a user's plan; setting or removing a grant; blocking or unblocking a user or a route; keeping a safety block or allowing a route. Each entry SHALL hold the administrator, the action, the target, the values before and after, the reason when one was given, and the time. A change SHALL NOT be applied unless its entry is stored with it.

#### Scenario: Grant recorded
- **WHEN** an administrator raises a user's `routes` grant from 50 to 500
- **THEN** an entry records that administrator, "set grant", the user, `routes` 50 before and 500 after, and the time

#### Scenario: Recording fails
- **WHEN** the audit entry for blocking a route cannot be stored
- **THEN** the route is not blocked and the administrator sees an error

#### Scenario: Flagged route allowed
- **WHEN** an administrator allows a route whose destination is flagged as malware
- **THEN** an entry records that administrator, the route, the address and threat that were approved, the reason and the time

#### Scenario: Block kept
- **WHEN** an administrator keeps a safety block
- **THEN** an entry records it with the addresses and threats that were reviewed, although the route's status didn't change
