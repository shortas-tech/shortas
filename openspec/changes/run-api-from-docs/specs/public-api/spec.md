# Spec Delta

## ADDED Requirements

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
