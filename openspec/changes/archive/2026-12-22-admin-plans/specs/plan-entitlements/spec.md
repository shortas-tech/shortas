# Spec Delta

## ADDED Requirements

### Requirement: Plan keys are fixed
A plan's key SHALL NOT change after the plan is created. A request to change it SHALL be refused and nothing SHALL be stored.

#### Scenario: Rename a key
- **WHEN** an admin saves the plan `pro` with the key `professional`
- **THEN** the request is refused, the message says that the key cannot be changed, and the plan is unchanged

#### Scenario: Rename a plan
- **WHEN** an admin saves the plan `pro` with the name "Professional" and the same key
- **THEN** the new name is stored

### Requirement: Outdated plan edits are refused
When an edit says which version of the plan it was based on, and the plan has changed since, the system SHALL refuse the edit as a conflict and store nothing.

#### Scenario: Two administrators edit a plan
- **GIVEN** two administrators who opened the same plan
- **WHEN** the first saves a new `routes` limit and the second then saves a new name
- **THEN** the second save is refused and the first one's `routes` limit stays

#### Scenario: Unchanged since it was opened
- **WHEN** an administrator saves a plan nobody else changed
- **THEN** the edit is stored

### Requirement: Impact of a plan edit
For a set of new values, a system admin SHALL be able to see, without storing anything, how many users on the plan are affected, how many resources of each kind would be suspended and restored, how many routes would stop and start redirecting, and how many users would lose or gain each feature. The result SHALL match what saving those values does if nothing else changes in between.

#### Scenario: Lower a limit
- **GIVEN** 120 users on Free, of whom 14 own more than 20 routes
- **WHEN** an admin asks for the impact of lowering `routes` from 50 to 20
- **THEN** 14 users are affected, and the routes beyond the oldest 20 of each are counted as suspended

#### Scenario: Covered by a grant
- **GIVEN** a user with 40 routes and a `routes` grant of 500
- **WHEN** an admin asks for the impact of lowering their plan's `routes` to 20
- **THEN** that user is not counted as affected

#### Scenario: Routes on a suspended domain
- **GIVEN** a user within their `routes` limit with 30 redirecting routes on their newest custom domain
- **WHEN** an admin asks for the impact of a `custom_domains` limit that suspends that domain
- **THEN** 1 domain is counted as suspended and 30 routes as stopping

#### Scenario: Route already stopped
- **GIVEN** a route that an administrator blocked
- **WHEN** an edit would also suspend it by plan
- **THEN** it is counted as suspended but not as stopping

#### Scenario: Raise a limit
- **GIVEN** a user with 10 routes suspended by plan
- **WHEN** an admin asks for the impact of a `routes` limit that covers them all
- **THEN** the 10 routes are counted as restored

#### Scenario: Invalid value
- **WHEN** an admin asks for the impact of a count on a flag key
- **THEN** the request is refused and the key is named, as for a save
