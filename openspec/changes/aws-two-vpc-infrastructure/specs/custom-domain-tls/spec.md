# Spec Delta

## ADDED Requirements

### Requirement: Custom domains on AWS
On AWS, HTTPS on a custom domain SHALL be served with that domain's own certificate, as in other environments. The addresses that customers point their domains at SHALL stay the same across deployments and infrastructure updates.

#### Scenario: Domain added on AWS
- **GIVEN** a verified custom domain in an AWS environment
- **WHEN** its certificate has been issued and a visitor opens a link on it over HTTPS
- **THEN** the domain's own certificate is presented and the visitor is redirected

#### Scenario: Infrastructure updated
- **WHEN** Click Router and its load balancer are updated
- **THEN** the public addresses do not change

### Requirement: Visitor address on AWS
On AWS, clicks SHALL be recorded with the visitor's own network address, over both HTTP and HTTPS.

#### Scenario: Visitor from another country
- **WHEN** a visitor opens a link over HTTPS on a custom domain
- **THEN** the click is recorded with the visitor's country, not the load balancer's
