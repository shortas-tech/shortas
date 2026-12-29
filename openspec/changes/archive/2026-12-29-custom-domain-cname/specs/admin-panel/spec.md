# admin-panel Specification

## MODIFIED Requirements

### Requirement: DNS records a domain needs
A custom domain's page SHALL list the TXT record, the target name if there is one, and the addresses the domain needs, the same values the owner sees in the dashboard. When the service's DNS settings cannot be read, the page SHALL say so and show everything else as usual.

#### Scenario: Custom domain
- **WHEN** an administrator opens the custom domain `go.example.com`
- **THEN** the page lists the TXT record `_shortas-domain-challenge.go.example.com` with the domain's challenge value, and the allowed addresses

#### Scenario: Target name set
- **WHEN** a target name is set and an administrator opens a custom domain
- **THEN** the page also lists the target name for a CNAME record

#### Scenario: DNS settings unavailable
- **WHEN** the DNS settings cannot be read
- **THEN** the page says that the records can't be shown now and shows the domain's status as usual
