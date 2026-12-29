# Spec Delta

## ADDED Requirements

### Requirement: Examples can be run
Every example command in the guide that calls the public API SHALL be possible to run on its page with the reader's own key, against the API of the same environment. The answer SHALL be shown with its status, as it was received. Where the address of the API is not known, the guide SHALL show the examples without a way to run them.

#### Scenario: First request
- **WHEN** a reader enters a valid key and runs the example that reads the workspace
- **THEN** they see the status 200 and their own workspace below the example

#### Scenario: Error
- **WHEN** a reader runs an example with a key that can only read, and the example creates a link
- **THEN** they see the status 403 and the answer with `API_KEY_READ_ONLY`

#### Scenario: No answer
- **WHEN** the API can't be reached
- **THEN** the page says so, and the reader can try again

#### Scenario: Without JavaScript
- **WHEN** a reader opens the page with JavaScript turned off
- **THEN** the examples are there to be copied, and nothing on the page offers to run them

### Requirement: Examples can be edited
Before running an example, the reader SHALL be able to change its path, parameters and body. The method and the address of the API SHALL be fixed. An example SHALL NOT run while it holds a placeholder, and SHALL say what to replace. The command to copy SHALL stay as written.

#### Scenario: Other search
- **WHEN** a reader changes `search=spring` to `search=summer` and runs the example
- **THEN** the answer has their links that match "summer"

#### Scenario: Placeholder
- **WHEN** an example still has `$ROUTE_ID` in its path or `go.example.com` in its body
- **THEN** it can't be run, and the page names what to replace and where to find it

#### Scenario: Body that is not JSON
- **WHEN** a reader leaves out a quotation mark in the body
- **THEN** the page says that it is not valid JSON, and nothing is sent

### Requirement: The guide keeps a key to itself
A key entered in the guide SHALL be sent only to the public API of the same environment. It SHALL be kept for the other pages of the guide in the same browser tab, and SHALL be gone when the tab is closed or the reader chooses to forget it. It SHALL be hidden while it is entered, and SHALL NOT appear in an address or in the example commands.

#### Scenario: Next page
- **WHEN** a reader enters a key and opens another page of the guide in the same tab
- **THEN** they can run its examples without entering the key again

#### Scenario: Forget the key
- **WHEN** a reader chooses to forget the key
- **THEN** no example can be run until a key is entered again

#### Scenario: Path to another address
- **WHEN** the edited path leads to another host or outside the public API
- **THEN** nothing is sent, and the page says which addresses are possible

### Requirement: Only the guide's own scripts run
The guide SHALL run only scripts that belong to it, and SHALL show answers of the API as text.

#### Scenario: Answer with markup
- **WHEN** an answer contains a tag that holds a script
- **THEN** the tag is shown as text and the script doesn't run

### Requirement: Clear about real data
Where examples can be run, the guide SHALL say that they work with the reader's real workspace and count towards the allowance of their keys. An example that deletes something SHALL ask for confirmation first.

#### Scenario: Deleting a link
- **WHEN** a reader runs the example that deletes a link
- **THEN** the page names the request and asks, and the link is only deleted after they confirm

## MODIFIED Requirements

### Requirement: Safe use of keys
The guide SHALL say that keys belong on servers and never in public web pages or apps, that the API doesn't prevent this mistake, and what to do when a key has leaked. For trying out the API in the guide, it SHALL recommend a read-only key with an expiry date.

#### Scenario: Leaked key
- **WHEN** a customer looks up what to do about a leaked key
- **THEN** they learn how to rotate it without the overlap or revoke it

#### Scenario: Key in a web page
- **WHEN** a customer looks up whether their website can call the API directly
- **THEN** they learn that it works, that every visitor could read the key and use it, and that their server should send the requests instead
