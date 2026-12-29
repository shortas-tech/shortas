# public-api Specification

## Purpose
Defines what customers' programs can do with an API key, how each request is kept within the key's workspace, and what answers they can rely on.

## Requirements

### Requirement: Requests with a key
The public API SHALL be served at `/public/v1` on the API's address and SHALL accept only API keys, sent as a bearer token. A key that is unknown, malformed, expired or revoked SHALL be refused with 401 and the code `API_KEY_INVALID`, without saying which of these applies.

#### Scenario: Valid key
- **WHEN** a program lists links with a valid key
- **THEN** it receives the links of the key's workspace

#### Scenario: Expired key
- **WHEN** a program uses an expired key
- **THEN** it receives 401 with `API_KEY_INVALID`

### Requirement: Keys work only in the public API
Every other part of the API SHALL refuse keys, including the dashboard's requests, administration and the MCP server.

#### Scenario: Dashboard request
- **WHEN** a key is used for a request of the dashboard, such as searching for users
- **THEN** it is refused with 401, and the message says that keys belong to the public API

#### Scenario: Key at the MCP server
- **WHEN** a client connects to the MCP server with a key
- **THEN** it is refused like a client without a valid token

### Requirement: Stable format
A released version of the public API SHALL NOT remove or rename requests or fields, or change their meaning. New requests and new fields in answers may be added. A field in a request that the API doesn't know SHALL be refused with 400 naming it.

#### Scenario: Misspelled field
- **WHEN** a program creates a link with the field `destinaton`
- **THEN** the answer is 400 naming that field, and no link is created

### Requirement: Read-only keys
A read-only key SHALL be refused with 403 and `API_KEY_READ_ONLY` for every request that creates, changes or deletes something.

#### Scenario: Create with a read-only key
- **WHEN** a read-only key is used to create a link
- **THEN** the answer is 403 with `API_KEY_READ_ONLY` and no link is created

### Requirement: Confined to one workspace
The key SHALL decide the workspace, and requests SHALL offer no way to name another one. A link or conversion of another workspace SHALL be answered with 404, even if the key's creator has access to it.

#### Scenario: Link in another workspace
- **WHEN** a key is used to read, edit or delete a link of another workspace its creator owns
- **THEN** the answer is 404 and nothing changes

#### Scenario: New link
- **WHEN** a program creates a link
- **THEN** the link is in the key's workspace and belongs to its Owner, like one created in the dashboard

#### Scenario: Statistics without a filter
- **WHEN** a program asks for statistics without naming a link
- **THEN** they cover all links of the key's workspace and no others

### Requirement: List and read links
The public API SHALL list a workspace's links in pages of 20, or up to 100 if asked, with a search over path and destination and a filter by status. A link SHALL have its ID, short URL, domain, path, destination, tags, rules, status and whether it is suspended by plan.

#### Scenario: Search
- **WHEN** a program searches for a part of a destination
- **THEN** the matching links are returned, with the number of results and pages

#### Scenario: Blocked link
- **WHEN** a program reads a link that a safety check blocked
- **THEN** its status is `blocked`

### Requirement: Create a link
Creating a link SHALL need a destination and the host name of a domain the workspace can use. Path, tags and rules SHALL be optional. Without a path, one SHALL be generated. The answer SHALL have the link with its short URL.

#### Scenario: Smallest request
- **WHEN** a program sends only a destination and a domain
- **THEN** a link with a generated path is created, and its short URL redirects to the destination

#### Scenario: Path is taken
- **WHEN** the path already exists on that domain
- **THEN** the answer is 409 and no link is created

#### Scenario: Someone else's domain
- **WHEN** the domain exists but the workspace can't use it
- **THEN** the answer is the same as for a domain that doesn't exist

### Requirement: Rules
Rules SHALL have the same criteria, order, limits and meaning as in the MCP server. A link with routing that rules can't express SHALL be marked as such, and changing its rules SHALL be refused.

#### Scenario: Rule by country
- **WHEN** a program creates a link with a rule for Germany
- **THEN** visitors from Germany go to the rule's destination and all others to the link's

#### Scenario: Link that mirrors
- **WHEN** a program sends rules for a link that uses mirroring
- **THEN** the request is refused and the link's routing is unchanged

### Requirement: Create links in bulk
A program SHALL be able to create up to 100 links in one request, with the same fields as a single one except rules. All SHALL be created, or none. The error SHALL name each failing link by its position.

#### Scenario: Two of 50 are taken
- **WHEN** a program sends 50 links and two paths are already taken
- **THEN** no link is created and both positions are named

### Requirement: Edit and delete a link
Editing SHALL change only the fields that are sent: destination, tags or rules. Domain, path, status and workspace SHALL NOT be changeable. Deleting SHALL remove one link at a time.

#### Scenario: New destination
- **WHEN** a program sends only a new destination
- **THEN** the link redirects there, and its tags and rules are unchanged

#### Scenario: Attempt to change the path
- **WHEN** a program sends a new path
- **THEN** the answer is 400 and the link is unchanged

#### Scenario: Delete
- **WHEN** a program deletes a link
- **THEN** the link stops redirecting and is no longer listed

### Requirement: Statistics
The public API SHALL give total, unique and bot clicks for a period with a value per day, and clicks by country, device, browser, source and link. A period SHALL be given in UTC days, be 30 days long by default and at most 366. Statistics SHALL be possible for the whole workspace or one link.

#### Scenario: Clicks of a campaign link
- **WHEN** a program asks for a link's statistics for last week
- **THEN** it receives the totals and seven daily values, with zero for days without clicks

#### Scenario: Over the click limit
- **WHEN** the Owner's `monthly_clicks` limit is exceeded
- **THEN** the answer is 402 naming `monthly_clicks`

### Requirement: Read conversions
The public API SHALL list the workspace's conversions and give each one's definition and key figures for a period. It SHALL need the Owner's `conversions` entitlement, and SHALL never return a conversion's secret key.

#### Scenario: Revenue of a month
- **WHEN** a program asks for a conversion's statistics for March
- **THEN** it receives conversions, conversion rate and net revenue per currency, equal to those in the dashboard

### Requirement: Read the workspace
The public API SHALL give the workspace's name and the Owner's limits with current usage, so that a program can tell how many links it can still create.

#### Scenario: Before an import
- **WHEN** a program reads the workspace
- **THEN** it learns the limit and the number of links in use

### Requirement: Domains for new links
The public API SHALL list the domains new links can use: the verified ones of the workspace's Owner and the shared ones.

#### Scenario: Admin's key
- **WHEN** the key of an Admin who isn't the Owner lists domains
- **THEN** it receives the Owner's domains and the shared ones, and not the Admin's own

### Requirement: No data about single visitors
The public API SHALL return only counted figures. It SHALL NOT return single clicks or visitors' IP addresses.

#### Scenario: Looking for raw clicks
- **WHEN** a developer looks through the public requests
- **THEN** none of them returns single clicks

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

### Requirement: Calls from web pages
Web pages of any site SHALL be able to send every request of the public API with a key, and to read the answer. This SHALL include errors, and the headers that tell how many requests are left and how long to wait. Only the key in the request SHALL give access, never a cookie or a sign-in of the browser.

#### Scenario: Request from another site
- **WHEN** a web page of another site lists links with a valid key
- **THEN** the browser lets the page read the links

#### Scenario: Error
- **WHEN** a web page sends a request with an expired key
- **THEN** the page can read the status 401 and the code `API_KEY_INVALID`

#### Scenario: Allowance used up
- **WHEN** a web page receives 429
- **THEN** it can read `Retry-After`

#### Scenario: Signed in to the dashboard
- **WHEN** a web page sends a request without a key from a browser that is signed in to the dashboard
- **THEN** the answer is 401

### Requirement: A browser's question costs nothing
The question a browser asks before a request (preflight) SHALL be answered without a key and SHALL NOT count towards the allowance.

#### Scenario: Browser asks first
- **WHEN** a browser asks whether a page of another site may create a link
- **THEN** it is allowed without a key, no link is created, and the allowance is unchanged

### Requirement: Other parts keep their rules for browsers
Opening the public API to web pages SHALL NOT change what web pages can do with the dashboard's API, the administration API or the MCP server.

#### Scenario: MCP server
- **WHEN** a web page of another site calls the MCP server
- **THEN** the answer is the same as before the public API was opened
