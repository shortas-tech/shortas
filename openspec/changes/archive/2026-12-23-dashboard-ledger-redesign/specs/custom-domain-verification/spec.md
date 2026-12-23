# Spec Delta

## ADDED Requirements

### Requirement: DNS instructions open while needed
On the Domains page, a domain's DNS instructions SHALL start open while the domain is not verified and closed once it is. The user SHALL be able to open and close them either way.

#### Scenario: Pending domain
- **WHEN** the owner opens Domains and `links.northwind.example` is pending
- **THEN** its DNS records are shown under its row, each with a control that copies its value

#### Scenario: Verified domain
- **WHEN** the owner opens Domains and `go.northwind.example` is verified
- **THEN** its DNS records are hidden until the owner opens them
