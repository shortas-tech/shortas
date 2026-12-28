# Spec Delta

## MODIFIED Requirements

### Requirement: Shared domains come only from administrator configuration
Shared domains SHALL be created automatically from the shared domains setting that administrators maintain. A user's request to add or update a domain SHALL NOT make it shared, and SHALL NOT change whether an existing domain is shared.

#### Scenario: Configured name is created at startup
- **WHEN** the service starts with `links.example.net` in the shared domains setting and no domain of that name exists
- **THEN** a shared domain `links.example.net` is created, not owned by any user, and offered to every user

#### Scenario: User asks for a shared domain
- **WHEN** a user adds `bank.example` with a request that asks for it to be shared
- **THEN** the request is refused with 400 naming the field, and no domain is created

#### Scenario: User tries to share an existing domain
- **WHEN** a user updates their own domain with a request that asks for it to be shared
- **THEN** the request is refused with 400 naming the field, and the domain stays unshared
