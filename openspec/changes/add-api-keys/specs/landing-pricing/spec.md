# Spec Delta

## MODIFIED Requirements

### Requirement: Hosted plan limits match the seeded plans
The Free, Pro and Agency options SHALL show the limits of the plans the hosted service seeds: links (routes), monthly clicks, custom domains, workspaces and workspace members, plus whether conversions, the MCP server and API access are included. Free SHALL show a price of 0 EUR, Pro SHALL show 9 EUR per month and Agency SHALL show 49 EUR per month.

#### Scenario: Free limits
- **WHEN** a visitor reads the Free option
- **THEN** it shows 0 EUR, 50 links, 10,000 clicks per month, 1 custom domain, 1 workspace and 2 workspace members, without conversions, the MCP server or API access

#### Scenario: Pro limits
- **WHEN** a visitor reads the Pro option
- **THEN** it shows 9 EUR per month, 1,000 links, 100,000 clicks per month, 3 custom domains, 3 workspaces and 10 workspace members, with conversions, the MCP server and API access included

#### Scenario: Agency limits
- **WHEN** a visitor reads the Agency option
- **THEN** it shows 49 EUR per month, 10,000 links, 1,000,000 clicks per month, 50 custom domains, 50 workspaces and 50 workspace members, with conversions, the MCP server and API access included
