# Spec Delta

## ADDED Requirements

### Requirement: One address
The landing site SHALL be served at the environment's main domain. Where a `www.` address exists, it SHALL redirect permanently to the same page at the main domain, keeping the query.

#### Scenario: Campaign link with www
- **WHEN** a visitor opens `https://www.shortas.com/?utm_source=news`
- **THEN** they are sent to `https://shortas.com/?utm_source=news`

#### Scenario: Asked once
- **GIVEN** a visitor who made a cookie choice at the main domain
- **WHEN** they later open the `www.` address
- **THEN** they are not asked again
