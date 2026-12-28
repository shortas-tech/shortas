# admin-panel Specification

## ADDED Requirements

### Requirement: Links from users and routes
A user's page SHALL link to each workspace they own and to their domains. A route's page SHALL link to its workspace and to its domain.

#### Scenario: From a route to its domain
- **WHEN** an administrator opens a route on `go.acme.com` and selects the domain
- **THEN** the page of `go.acme.com` is shown

## REMOVED Requirements

### Requirement: Links to workspaces and domains
**Reason**: Every route belongs to a workspace now, so its scenario for a route without one can't happen.
**Migration**: "Links from users and routes" replaces it and keeps everything else.
