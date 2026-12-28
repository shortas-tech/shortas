# Spec Delta

## MODIFIED Requirements

### Requirement: Entitlement keys
Entitlement keys SHALL be a fixed set defined by the system. Each key SHALL be either a flag (on or off) or a limit (a non-negative count, or unlimited). The keys SHALL be `conversions`, `mcp` and `api` (flags), `custom_domains`, `workspaces`, `workspace_members`, `routes` and `monthly_clicks` (limits). The seeded Pro and Agency plans SHALL have `mcp` and `api` on and the seeded Free plan SHALL have them off.

#### Scenario: Unknown key rejected
- **WHEN** an admin sets a value for a key the system does not define
- **THEN** the request is rejected and the unknown key is named

#### Scenario: Wrong value type
- **WHEN** an admin sets a count on a flag key, or a flag on a limit key
- **THEN** the request is rejected and the key is named

#### Scenario: Key missing from a plan
- **WHEN** a plan has no value for a key
- **THEN** the key resolves to its most restrictive value: off for a flag, zero for a limit

#### Scenario: New limit keys
- **WHEN** an admin sets `routes` to 50 and `monthly_clicks` to 10000 on a plan
- **THEN** both values are stored and resolved for users on that plan

#### Scenario: MCP access by plan
- **WHEN** the plans are seeded
- **THEN** Pro and Agency have `mcp` on and Free has it off, and an admin can change any of them or grant `mcp` to one user

#### Scenario: API access by plan
- **WHEN** the plans are seeded
- **THEN** Pro and Agency have `api` on and Free has it off, and an admin can change any of them or grant `api` to one user

### Requirement: Seeded plans
A new installation SHALL start with the plans Free, Pro and Agency. Free SHALL be the default and have no price. Pro SHALL cost 9 EUR per month and Agency 49 EUR per month.

#### Scenario: Free
- **WHEN** a new installation is set up
- **THEN** Free allows 50 routes, 10,000 monthly clicks, 1 custom domain, 1 workspace and 2 workspace members, with `conversions`, `mcp` and `api` off

#### Scenario: Pro
- **WHEN** a new installation is set up
- **THEN** Pro allows 1,000 routes, 100,000 monthly clicks, 3 custom domains, 3 workspaces and 10 workspace members, with `conversions`, `mcp` and `api` on

#### Scenario: Agency
- **WHEN** a new installation is set up
- **THEN** Agency allows 10,000 routes, 1,000,000 monthly clicks, 50 custom domains, 50 workspaces and 50 workspace members, with `conversions`, `mcp` and `api` on
