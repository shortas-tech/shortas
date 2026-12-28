# Spec Delta

## Purpose

Defines what customers' programs can do with an API key, how each request is kept within the key's workspace, and what answers they can rely on.

## ADDED Requirements

### Requirement: Requests with a key
The API SHALL accept an API key as a bearer token. A key that is unknown, malformed, expired or revoked SHALL be refused with 401 and the code `API_KEY_INVALID`, without saying which of these applies. The MCP server SHALL NOT accept keys.

#### Scenario: Valid key
- **WHEN** a program lists links with a valid key
- **THEN** it receives the links of the key's workspace

#### Scenario: Expired key
- **WHEN** a program uses an expired key
- **THEN** it receives 401 with `API_KEY_INVALID`

#### Scenario: Key at the MCP server
- **WHEN** a client connects to the MCP server with a key
- **THEN** it is refused like a client without a valid token

### Requirement: Only public requests accept keys
Keys SHALL be accepted only for requests the guide documents: links (list, search, read, create, edit, delete, and create and delete in bulk), statistics, conversions, and reading domains, the workspace and its entitlements. Any other request SHALL be refused with 403 and `API_KEY_NOT_ALLOWED`. This includes administration, billing, members, invitations, user search and rotating a conversion's secret.

#### Scenario: Request that isn't public
- **WHEN** a key is used to search for users
- **THEN** the answer is 403 with `API_KEY_NOT_ALLOWED`

#### Scenario: New internal request
- **WHEN** a request is added to the API without being made public
- **THEN** it refuses keys

### Requirement: Read-only keys
A read-only key SHALL be refused with 403 and `API_KEY_READ_ONLY` for every request that creates, changes or deletes something.

#### Scenario: Create with a read-only key
- **WHEN** a read-only key is used to create a link
- **THEN** the answer is 403 with `API_KEY_READ_ONLY` and no link is created

### Requirement: Confined to one workspace
A request with a key SHALL only read or change what belongs to the key's workspace. Naming anything of another workspace SHALL be answered with 404, even if the key's creator has access to it. A request that names no workspace SHALL act in the key's workspace.

#### Scenario: Link in another workspace
- **WHEN** a key is used to read, edit or delete a link of another workspace its creator owns
- **THEN** the answer is 404 and nothing changes

#### Scenario: No workspace named
- **WHEN** a program creates a link without naming a workspace
- **THEN** the link is created in the key's workspace

#### Scenario: Statistics without a filter
- **WHEN** a program asks for statistics without naming a workspace
- **THEN** they cover only the links of the key's workspace

#### Scenario: Moving a link away
- **WHEN** a key is used to move a link to another workspace, or out of its workspace
- **THEN** the request is refused and the link stays where it is

#### Scenario: Bulk with one foreign link
- **WHEN** a key is used to delete links in bulk and one of them is in another workspace
- **THEN** the answer is 404 and no link is deleted

#### Scenario: List of workspaces
- **WHEN** a program lists workspaces with a key
- **THEN** it receives only the key's workspace

### Requirement: Domains for new links
Reading domains with a key SHALL give the domains that links in its workspace can use: those of the workspace's Owner and the shared ones.

#### Scenario: Admin's key
- **WHEN** the key of an Admin who isn't the Owner lists domains
- **THEN** it receives the Owner's domains and the shared ones, and not the Admin's own

### Requirement: Generated short links
Creating a link without a short path SHALL generate one, for a single link and for each such link in a bulk request.

#### Scenario: Bulk without short paths
- **WHEN** a program creates 20 links in bulk without short paths
- **THEN** each link gets its own generated path

### Requirement: No visitor addresses
Click data read with a key SHALL NOT contain visitors' IP addresses.

#### Scenario: Raw clicks
- **WHEN** a program reads the list of clicks
- **THEN** no entry contains an IP address

### Requirement: Same rules as the dashboard
Requests with a key SHALL follow the same roles, plan limits, suspensions and checks of destinations as the dashboard, and SHALL report refusals with the same codes.

#### Scenario: Link limit reached
- **WHEN** a program creates a link while the Owner's `routes` limit is reached
- **THEN** the answer is 402 naming `routes`, with limit and usage, and no link is created

#### Scenario: Suspended workspace
- **WHEN** a program changes a link in a workspace that is suspended by plan
- **THEN** the answer is 402 and nothing changes

### Requirement: Own allowance
Requests with keys SHALL have an allowance of 300 a minute per person, with up to 60 at once, shared by all their keys and separate from the dashboard and AI assistants. Above it, the answer SHALL be 429, and `Retry-After` SHALL say after how many seconds a request is possible again.

#### Scenario: Busy script
- **WHEN** a script has used up the allowance of its creator's keys
- **THEN** the creator can still work in the dashboard

#### Scenario: Two keys
- **WHEN** a person uses two keys at the same time
- **THEN** both draw on the same allowance

#### Scenario: Waiting as told
- **WHEN** a program waits as long as `Retry-After` says and nothing else uses the allowance
- **THEN** its next request is accepted
