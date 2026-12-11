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

### Requirement: Self-hosting alternative
The pricing section SHALL state that self-hosting the open-source edition of Shortas is free under the MIT license, and SHALL link to the landing page's open-source section.

#### Scenario: Self-host note
- **WHEN** a visitor reads below the pricing options
- **THEN** they see that self-hosting the open-source edition is free under the MIT license, with a link to the open-source section
