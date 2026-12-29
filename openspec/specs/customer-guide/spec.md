# customer-guide Specification

## Purpose

Gives customers of the hosted service one public place that explains how to do things with Shortas, in their words, and that always matches the version they are using.

## Requirements

### Requirement: Public address
The guide SHALL be served over HTTPS at `docs.<domain>` of each environment, and SHALL open for visitors who are not signed in anywhere.

#### Scenario: Opening the guide
- **WHEN** a visitor who is not signed in opens `https://docs.<domain>/`
- **THEN** the guide's start page loads

### Requirement: Pages have their own addresses
Every page of the guide SHALL have its own address that can be opened directly and shared. An address without a page SHALL be answered with status 404 and a page that leads back to the guide.

#### Scenario: Opening a page directly
- **WHEN** a visitor opens the address of the page about domains
- **THEN** that page loads, not the start page

#### Scenario: Unknown address
- **WHEN** a visitor opens an address that has no page
- **THEN** the answer has status 404 and shows a link to the start page

### Requirement: Subjects covered
The guide SHALL explain how to create links with QR codes and previews, use an own domain, route visitors by rules, read statistics, track conversions, work with others in a workspace, understand plans and limits, deal with a blocked link, connect an AI assistant, and use the API.

#### Scenario: Setting up a domain
- **WHEN** a customer follows the page about domains with a domain they control
- **THEN** they can add it, create the DNS records it needs, and tell when it is ready or what is wrong

#### Scenario: A blocked link
- **WHEN** a customer looks up why their link is blocked
- **THEN** they find each possible reason and what they can do about it

### Requirement: Written for customers
The guide SHALL use the names shown in the dashboard. It SHALL NOT mention self-hosting, an open-source edition, internal services, or functions only system administrators have, and SHALL NOT link to a source code repository.

#### Scenario: Looking for internals
- **WHEN** a reader looks through every page and the navigation
- **THEN** they find no link to GitHub and nothing about how to host or operate Shortas

### Requirement: Honest about plans and limits
The guide SHALL describe only what the released product does. A function that not every plan includes SHALL be marked with the plan it needs.

#### Scenario: A function of a paid plan
- **WHEN** a reader opens the page about conversion tracking
- **THEN** it says at the top which plan includes it

### Requirement: Matches the released version
A release of the product SHALL publish the guide from the same commit. Changes to the guide SHALL NOT be visible in an environment before that environment's release.

#### Scenario: Merged but not released
- **WHEN** a page about a new function is merged and `prod` has not been released since
- **THEN** the guide of `prod` does not show it

#### Scenario: Going back
- **WHEN** an operator releases an earlier commit
- **THEN** the guide shows that commit's pages, and pages added later are gone

### Requirement: No wrong addresses
The guide SHALL NOT show an address that belongs to another environment. Where a customer needs an address or key, the guide SHALL use this environment's own or say where the dashboard shows it.

#### Scenario: Connecting an assistant
- **WHEN** a customer follows the page about AI assistants
- **THEN** they take the server address from the dashboard, or see the address of the environment they are using

### Requirement: Images show the real product
Diagrams in the guide SHALL be images, not drawings made of text characters. A picture of the dashboard SHALL be a screenshot of the product with example data, never a drawing presented as one. Every image that carries information SHALL have a text alternative that says the same.

#### Scenario: Reading without seeing the image
- **WHEN** a reader with a screen reader reaches the diagram of how routing rules are applied
- **THEN** its text alternative or the text beside it gives the same order of steps

#### Scenario: Picture of the dashboard
- **WHEN** a page shows how the form for a new link looks
- **THEN** the picture is a screenshot, without data of real customers

### Requirement: Search
The guide SHALL offer a search over the text of all its pages that needs no account and sends nothing to a third party.

#### Scenario: Searching
- **WHEN** a reader searches for "CNAME" or "refund"
- **THEN** the pages that contain it are listed and can be opened

### Requirement: Usable by everyone
The guide SHALL work from 360px width without sideways page scrolling, by keyboard with a visible focus, with text contrast that meets WCAG AA in light and dark. Its text SHALL be readable without JavaScript.

#### Scenario: On a phone
- **WHEN** a reader opens any page on a screen 360px wide
- **THEN** the page does not scroll sideways and the navigation can be opened

#### Scenario: Without JavaScript
- **WHEN** a reader opens a page with JavaScript turned off
- **THEN** its text, images and links are there

### Requirement: No broken links
A change that breaks a link between pages of the guide SHALL be refused before it is merged.

#### Scenario: Renamed page
- **WHEN** a pull request renames a page that another page links to
- **THEN** its checks fail and name the broken link

### Requirement: API reference for customers
The guide SHALL have a section about the API that explains keys and describes every request that accepts them, with its fields, an example and its answer. It SHALL say at the top which plans include API access. It SHALL NOT link to the generated reference or describe requests that refuse keys.

#### Scenario: First request
- **WHEN** a developer on Pro follows the first page of the section
- **THEN** they create a key, find the address of the API, and create a link with one command

#### Scenario: Looking for the generated reference
- **WHEN** a reader looks through the section
- **THEN** they find no link to Swagger and no request that only staff or the dashboard can make

### Requirement: API reference stays complete
A change that makes the described requests differ from those that accept keys SHALL be refused before it is merged.

#### Scenario: Undocumented request
- **WHEN** a pull request lets keys use another request without describing it in the guide
- **THEN** its checks fail and name the request

#### Scenario: Description of a removed request
- **WHEN** a pull request describes a request that doesn't accept keys
- **THEN** its checks fail and name the request

### Requirement: Safe use of keys
The guide SHALL say that keys belong on servers and never in public web pages or apps, that the API doesn't prevent this mistake, and what to do when a key has leaked. For trying out the API in the guide, it SHALL recommend a read-only key with an expiry date.

#### Scenario: Leaked key
- **WHEN** a customer looks up what to do about a leaked key
- **THEN** they learn how to rotate it without the overlap or revoke it

#### Scenario: Key in a web page
- **WHEN** a customer looks up whether their website can call the API directly
- **THEN** they learn that it works, that every visitor could read the key and use it, and that their server should send the requests instead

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
