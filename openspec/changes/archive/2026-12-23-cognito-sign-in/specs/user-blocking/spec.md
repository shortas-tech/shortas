# Spec Delta

## MODIFIED Requirements

### Requirement: Administrator blocks a user
A system administrator SHALL be able to block any user except another system administrator or themselves, with a reason. The block SHALL take effect within one minute and SHALL be stored by the system itself, without changing the user's sign-in account.

#### Scenario: Block a spammer
- **WHEN** an administrator blocks a user with the reason "spam campaign"
- **THEN** the user shows as blocked in the users list with that reason, the date and the administrator who blocked them

#### Scenario: Block an administrator
- **WHEN** an administrator tries to block a user who is a system administrator (the Keycloak realm role `admin`, or membership of the Cognito group `admin`)
- **THEN** the request is refused and nothing changes
