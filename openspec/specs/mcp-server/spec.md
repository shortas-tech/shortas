# mcp-server Specification

## Purpose

Lets customers use Shortas from any MCP client (such as Claude.ai, Claude Desktop or Cursor): signing in with their Shortas account, then creating, updating and analyzing links through tools that act with exactly the access and plan limits they have in the dashboard.

## Requirements

### Requirement: Remote MCP endpoint
The management API SHALL serve an MCP server over the Streamable HTTP transport at `/mcp` on the API's public origin. Any signed-in customer SHALL be able to connect and list the tools; calling them requires the `mcp` entitlement (see "MCP access requires the plan entitlement").

#### Scenario: Client connects with a valid token
- **WHEN** an MCP client sends an `initialize` request to `/mcp` with a valid access token
- **THEN** the server completes initialization and advertises the tools capability

#### Scenario: Client lists tools
- **WHEN** an initialized client requests the tool list
- **THEN** the server returns exactly the v1 tools defined in this spec, each with a description and an input schema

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

### Requirement: Unauthenticated requests are challenged
A request to `/mcp` without a valid access token SHALL be refused with HTTP 401 and a `WWW-Authenticate: Bearer` header whose `resource_metadata` parameter gives the URL of the API's protected-resource metadata.

#### Scenario: No token
- **WHEN** a client sends a request to `/mcp` with no `Authorization` header
- **THEN** the server responds 401 with a `WWW-Authenticate` header naming the protected-resource metadata URL

#### Scenario: Expired or invalid token
- **WHEN** a client sends a request to `/mcp` with an expired, malformed or wrongly signed token, or one with the wrong issuer or audience
- **THEN** the server responds 401 with the same challenge and does not run any tool

### Requirement: Protected-resource metadata
The API SHALL publish OAuth protected-resource metadata (RFC 9728) at `/.well-known/oauth-protected-resource`, without authentication, naming the MCP resource and the Keycloak realm as its authorization server.

#### Scenario: Client discovers the authorization server
- **WHEN** a client fetches `/.well-known/oauth-protected-resource`
- **THEN** it receives JSON whose `resource` is the MCP endpoint URL and whose `authorization_servers` contains the Keycloak realm issuer URL

### Requirement: Customers authorize MCP clients with their Shortas login
An MCP client SHALL be able to register with the authorization server without manual setup by Shortas, and to obtain an access token for the MCP resource through the authorization code flow with PKCE, with the customer signing in with their existing Shortas account.

#### Scenario: First connection from a new client
- **WHEN** a customer adds the Shortas MCP URL to an MCP client that has never connected before
- **THEN** the client registers, the customer is sent to the Shortas sign-in page, and after signing in the client holds a token that `/mcp` accepts

#### Scenario: Customer sees what they are granting
- **WHEN** an MCP client requests authorization for the first time
- **THEN** the customer is shown which client is asking and that it will be able to read and change their links before access is granted

### Requirement: Tools act as the signed-in user
Every tool call SHALL be performed as the user the access token belongs to, with the same workspace access, roles and resource ownership rules as the same action in the dashboard. A tool SHALL never return or change data the user cannot access in the dashboard.

#### Scenario: Link in another customer's workspace
- **WHEN** a tool is called with the ID of a link, domain or workspace the user has no access to
- **THEN** the tool fails with a not-found or forbidden error and reveals nothing about that resource

#### Scenario: Shared workspace member
- **WHEN** a member of a shared workspace searches or reads stats in that workspace
- **THEN** results include links owned by other members of that workspace, as they would in the dashboard

### Requirement: Workspace selection
Every workspace-scoped tool SHALL accept an optional `workspace_id`. When it is omitted, the tool SHALL act in the user's personal workspace. When it names a workspace the user cannot access, the tool SHALL fail without acting. When it is omitted and the user has no personal workspace yet, the tool SHALL fail without acting or creating one, telling the user to open the Shortas dashboard once to set up their account.

#### Scenario: No workspace given
- **WHEN** `create_link` is called without `workspace_id`
- **THEN** the link is created in the user's personal workspace

#### Scenario: Workspace given
- **WHEN** `search_links` is called with the ID of a shared workspace the user belongs to
- **THEN** only links in that workspace are searched

#### Scenario: Account not set up yet
- **WHEN** a user who signed up through an MCP client and has never opened the dashboard calls `create_link` without `workspace_id`
- **THEN** the tool fails with an error telling them to open the Shortas dashboard once to set up their account, and no workspace or link is created

### Requirement: Plan limits apply to tool calls
Tool calls SHALL be subject to the same plan entitlements, limits and suspensions as the dashboard. A refusal because of the plan SHALL be returned as a tool error that names the entitlement key, its current value and, for limits, the current usage, so the agent can explain it to the user.

#### Scenario: Route limit reached
- **WHEN** `create_link` is called by a user whose routes already reach their `routes` limit
- **THEN** the tool fails with an upgrade-required error naming `routes`, the limit and the usage, and no link is created

#### Scenario: Monthly clicks exceeded
- **WHEN** `get_link_stats` is called while the owner's clicks this month exceed their `monthly_clicks` limit
- **THEN** the tool fails with an upgrade-required error naming `monthly_clicks`, the limit and the usage

#### Scenario: Suspended workspace
- **WHEN** `create_link` or `update_link` targets a plan-suspended, read-only workspace
- **THEN** the tool fails and nothing is changed

### Requirement: Tool errors are reported as tool results
Validation, access, conflict and plan errors from a tool SHALL be returned as MCP tool results marked as errors, with a message an agent can act on. Protocol-level errors SHALL be reserved for malformed MCP requests and unknown tools.

#### Scenario: Link already taken
- **WHEN** `create_link` is called with a custom short path already used on that domain
- **THEN** the tool returns an error result saying the link already exists on that domain

### Requirement: Discovery tools
The server SHALL provide `list_workspaces`, returning the workspaces the user belongs to with their ID, name, the user's role and whether it is the personal workspace; and `list_domains`, returning the domains usable for new links in a workspace, including shared domains, with their ID, host and status.

#### Scenario: Agent finds where it can create links
- **WHEN** an agent calls `list_workspaces` and then `list_domains` for one of them
- **THEN** it receives domain IDs it can pass to `create_link` for that workspace

### Requirement: Search and read links
The server SHALL provide `search_links`, which finds links in a workspace by text over short link and destination, optionally filtered by status (active or blocked), returning at most 100 results per page with paging; and `get_link`, which returns one link's full details including its short URL, destination, tags, conditional rules, status and whether it is suspended by plan.

#### Scenario: Search by destination
- **WHEN** `search_links` is called with a query matching a destination URL
- **THEN** links whose destination matches are returned with their IDs and short URLs

#### Scenario: Page size capped
- **WHEN** `search_links` is called asking for more than 100 results
- **THEN** at most 100 results are returned along with a way to fetch the next page

### Requirement: Create a link
The server SHALL provide `create_link`, which creates one link from a destination URL on a domain, with an optional custom short path, tags and conditional rules. When no short path is given, one SHALL be generated. The result SHALL include the new link's ID and full short URL.

#### Scenario: Shorten a URL
- **WHEN** `create_link` is called with a destination and a domain ID
- **THEN** a link is created, and its short URL is returned and redirects to the destination

#### Scenario: Create a link with rules
- **WHEN** `create_link` is called with a rule sending iOS visitors to an App Store URL
- **THEN** iOS visitors are redirected to the App Store URL and other visitors to the link's destination

#### Scenario: Invalid rule
- **WHEN** `create_link` is called with a rule that has no criterion or an invalid destination
- **THEN** no link is created and the error names the rule by its position

### Requirement: Conditional rules
A link's conditional rules SHALL each have a destination and at least one criterion: countries (two-letter codes), languages (two-letter codes), operating systems, browsers, devices, days of the week, days of the month, dates, or a percentage of the clicks that reach the rule. A rule SHALL match a click when all of its criteria match, on the same terms as the same rule set in the dashboard, including device types. Rules SHALL be checked in order and the first matching rule SHALL decide the destination; clicks matching no rule SHALL go to the link's destination. A link SHALL have at most 20 rules, and each rule destination SHALL be validated like the link's destination. Rules set in the dashboard that the tools cannot express SHALL be returned as stored, marked as such.

#### Scenario: First match wins
- **WHEN** a link has a rule for Android visitors in the US followed by a rule for all Android visitors, and an Android visitor from Germany clicks it
- **THEN** the visitor is redirected to the second rule's destination

#### Scenario: Too many rules
- **WHEN** `create_link` or `update_link` is called with more than 20 rules
- **THEN** the tool fails without changing anything and states the 20-rule maximum

#### Scenario: Device type in a rule
- **WHEN** a rule lists the device "Mobile" and a visitor clicks on an iPhone
- **THEN** the visitor is redirected to the rule's destination

### Requirement: Bulk create links
The server SHALL provide `bulk_create_links`, which creates up to 100 links in one call with the same inputs as `create_link` except conditional rules. The batch SHALL succeed or fail as a whole: if any link is invalid, conflicts or would exceed the plan's `routes` limit, no link SHALL be created and the error SHALL identify the failing entries.

#### Scenario: Batch created
- **WHEN** `bulk_create_links` is called with 20 valid links
- **THEN** all 20 are created and returned with their IDs and short URLs, in input order

#### Scenario: Batch too large
- **WHEN** `bulk_create_links` is called with more than 100 links
- **THEN** the tool fails without creating any link and states the 100-link maximum

#### Scenario: One entry conflicts
- **WHEN** one entry in a batch uses a short path already taken on its domain
- **THEN** no link in the batch is created and the error identifies that entry

### Requirement: Update a link
The server SHALL provide `update_link`, which changes a link's destination, or replaces its tags or its conditional rules; an empty list of rules SHALL remove them. Fields not given SHALL be left unchanged. It SHALL NOT change a link's status, delete a link or move it to another domain. It SHALL refuse to change the rules of a link whose routing is not plain or conditional (for example mirroring or a challenge), leaving that routing as it is.

#### Scenario: Change destination
- **WHEN** `update_link` is called with a link ID and a new destination
- **THEN** the link redirects to the new destination and its other fields are unchanged

#### Scenario: Replace rules
- **WHEN** `update_link` is called with a list of rules for a link that already has rules
- **THEN** the link's rules are exactly the given list, and its destination and tags are unchanged

#### Scenario: Remove rules
- **WHEN** `update_link` is called with an empty list of rules
- **THEN** every click goes to the link's destination

#### Scenario: Rules kept when not given
- **WHEN** `update_link` is called with only a new destination for a link that has rules
- **THEN** its rules are unchanged

#### Scenario: Other routing left alone
- **WHEN** `update_link` is called with rules for a link that uses mirroring routing
- **THEN** the tool fails with a validation error and the link's routing is unchanged

#### Scenario: Blocked link stays blocked
- **WHEN** `update_link` is called for a link blocked by the safety check
- **THEN** its status is unchanged, whatever else is updated

### Requirement: QR code
The server SHALL provide `get_qr_code`, which returns a time-limited download URL for the QR code image saved for a link from the dashboard. The server SHALL NOT render QR codes. When no QR code has been saved, the tool SHALL return a normal (non-error) result saying so and that one can be designed in the dashboard.

#### Scenario: QR code saved
- **WHEN** `get_qr_code` is called for a link the user can access and whose QR code was saved from the dashboard
- **THEN** the result contains a download URL for that image and when the URL expires

#### Scenario: No QR code saved
- **WHEN** `get_qr_code` is called for a link the user can access that has no saved QR code
- **THEN** the result is not an error, contains no download URL, and says no QR code has been saved and that it can be created in the dashboard

#### Scenario: Inaccessible link
- **WHEN** `get_qr_code` is called for a link the user cannot access
- **THEN** the tool fails with a not-found error and returns no URL

### Requirement: Link analytics
The server SHALL provide `get_link_stats`, returning a link's clicks over a date range, with a time series and breakdowns by country, device and browser; and `get_workspace_top_links`, returning a workspace's most-clicked links over a date range. The date range SHALL default to the last 30 days.

#### Scenario: Stats for a campaign link
- **WHEN** `get_link_stats` is called for a link with a date range
- **THEN** the result gives total clicks, a daily series and the top countries, devices and browsers for that range

#### Scenario: Top links this month
- **WHEN** `get_workspace_top_links` is called without a date range
- **THEN** the links with the most clicks in the last 30 days are returned, most clicked first

### Requirement: Conversion summary
The server SHALL provide `get_conversion_summary`, returning a workspace's conversion totals over a date range, optionally for one link. It SHALL be read-only, and it SHALL fail with upgrade required when the workspace owner lacks the `conversions` entitlement.

#### Scenario: Workspace without conversions entitlement
- **WHEN** `get_conversion_summary` is called for a workspace whose owner's plan lacks `conversions`
- **THEN** the tool fails with an upgrade-required error naming `conversions`

### Requirement: Plan usage
The server SHALL provide `get_plan_usage`, returning the owner's plan name and, for each limited entitlement of a workspace, its limit and current usage, including routes and clicks this month, and whether the conversions and MCP features are on.

#### Scenario: Agent checks headroom before bulk create
- **WHEN** `get_plan_usage` is called for a workspace
- **THEN** the result includes the `routes` limit and current route count, so the agent can tell how many links it can still create

### Requirement: No destructive tools
The v1 server SHALL NOT expose any tool that deletes links, manages domains, creates or changes conversions, manages workspaces, members or invitations, or performs admin actions.

#### Scenario: Agent asked to delete a link
- **WHEN** the tool list is inspected
- **THEN** it contains no tool that can delete a link or change a domain, workspace, membership or plan
