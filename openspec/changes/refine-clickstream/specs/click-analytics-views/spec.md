# Spec Delta

## ADDED Requirements

### Requirement: Clickstream shows a route as one address
Each Clickstream event SHALL show its route as one address, the domain and the path joined by exactly one slash, without a scheme. The path SHALL stand out from the domain. A long address SHALL be shown whole, and SHALL wrap after a slash before it wraps inside a path segment. Selecting and copying it SHALL give the address without added spaces.

#### Scenario: Short address
- **WHEN** the Clickstream lists a click on the route `spring-sale` of `go.acme.com`
- **THEN** its row shows `go.acme.com/spring-sale`

#### Scenario: Path stored with a slash
- **WHEN** the route's path is stored as `/spring-sale`
- **THEN** its row shows `go.acme.com/spring-sale` with one slash

#### Scenario: Long address
- **WHEN** the address `links.brightside.agency/clients/northwind/summer-lookbook-2026` does not fit on one line
- **THEN** it wraps after a slash and every character is visible

#### Scenario: Domain unknown
- **WHEN** an event has a path but no domain
- **THEN** its row shows the path alone, without a leading slash

#### Scenario: Route unknown
- **WHEN** an event has neither a path nor a domain, for example because the route was deleted
- **THEN** its row shows "Unknown route" and still shows the destination

### Requirement: Clickstream search finds the shown address
The Clickstream search SHALL match the route's address as it is shown, in addition to the destination, city and country, and SHALL ignore letter case.

#### Scenario: Search across the slash
- **WHEN** a member searches for `go.acme.com/spring`
- **THEN** events of `go.acme.com/spring-sale` are listed

#### Scenario: Search by one part
- **WHEN** a member searches for `spring-sale` or for `go.acme.com`
- **THEN** events of `go.acme.com/spring-sale` are listed

### Requirement: Clickstream rows are evenly spaced
Clickstream events SHALL have the same space above their content as below it, on every row. The key figures, the section heading and the event rows SHALL share one left edge. The tint of a bot row SHALL extend past its content on both sides without moving that content out of its column.

#### Scenario: Rows of different heights
- **WHEN** a member views a one-line address, a wrapped address and a bot event on a 1440px-wide viewport
- **THEN** the space between each row's content and its lines is the same on all three

#### Scenario: Bot event
- **WHEN** a bot event is listed between two other events
- **THEN** its time starts at the same position as theirs, with tint visible to its left

#### Scenario: Phone
- **WHEN** a member opens the Clickstream on a 360px-wide viewport
- **THEN** each event uses the full width, its time is fully visible, and the page does not scroll sideways
