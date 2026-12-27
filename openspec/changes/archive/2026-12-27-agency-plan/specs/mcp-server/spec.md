# Spec Delta

## MODIFIED Requirements

### Requirement: MCP access requires the plan entitlement
Every tool call SHALL be refused with an upgrade-required tool error naming `mcp` unless the signed-in user's own plan, or a grant to them, has the `mcp` entitlement on. The check SHALL use the caller's entitlements, not those of the workspace the tool acts in, and SHALL happen before the tool reads or changes anything. The error message SHALL say that the plan does not include AI assistant access and that upgrading to Pro or Agency enables it.

#### Scenario: Free plan
- **WHEN** a user on the Free plan calls `create_link`
- **THEN** the tool fails with an upgrade-required error naming `mcp`, and no link is created

#### Scenario: Pro plan
- **WHEN** a user on the Pro plan calls `search_links`
- **THEN** the tool runs as specified

#### Scenario: Agency plan
- **WHEN** a user on the Agency plan calls `search_links`
- **THEN** the tool runs as specified

#### Scenario: Connecting without the entitlement
- **WHEN** a user on the Free plan connects an MCP client
- **THEN** sign-in, initialization and the tool list succeed, so the agent can explain why its tool calls are refused
