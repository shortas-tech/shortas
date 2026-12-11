# Spec Delta

## MODIFIED Requirements

### Requirement: Configurable sales address
The sales address SHALL be configurable at deploy time, in the same way as the dashboard URL, and SHALL default to `sales@shortas.com` when no value is set.

#### Scenario: Default address
- **WHEN** the landing page is deployed without a sales address
- **THEN** "Contact sales" opens an email to `sales@shortas.com`

#### Scenario: Configured address
- **WHEN** the landing page is deployed with the sales address set to `hello@example.com`
- **THEN** "Contact sales" opens an email to `hello@example.com`
