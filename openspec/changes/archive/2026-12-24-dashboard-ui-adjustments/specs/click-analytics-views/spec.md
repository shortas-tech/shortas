# Spec Delta

## ADDED Requirements

### Requirement: Clickstream shows a click's place by name
Each Clickstream event SHALL show its place as the country's English name followed by the city, separated by a comma. When the city is not known, it SHALL show the country alone.

#### Scenario: Country and city known
- **WHEN** a click was recorded with country `de` and location `Berlin`
- **THEN** its row shows "Germany, Berlin"

#### Scenario: City not known
- **WHEN** a click was recorded with country `gb` and its location is empty or "Unknown"
- **THEN** its row shows "United Kingdom", without a comma or "Unknown"

#### Scenario: Nothing known
- **WHEN** a click was recorded with neither a country nor a location
- **THEN** its row shows "Unknown" once

#### Scenario: Only the city known
- **WHEN** a click was recorded with location `Berlin` and no country
- **THEN** its row shows "Unknown, Berlin"

### Requirement: Countries shown by name
Wherever the dashboard shows a country, it SHALL show the English name of every assigned ISO 3166-1 country code. A code without a name SHALL be shown in capitals.

#### Scenario: Small country
- **WHEN** Top Countries lists clicks recorded with country `sg`
- **THEN** they are listed as "Singapore"

#### Scenario: Bahrain
- **WHEN** clicks are recorded with country `bh`
- **THEN** they are listed as "Bahrain", and Bhutan is not coloured on the map for them

#### Scenario: Unassigned code
- **WHEN** a click is recorded with country `zz`
- **THEN** its country is shown as "ZZ"

### Requirement: Top Performing Routes shows one address per route
Top Performing Routes SHALL show each route in one column as its domain and path joined by exactly one slash, without a scheme. The address SHALL link to the route's analytics. A long address SHALL be shown whole without the page scrolling sideways.

#### Scenario: Short address
- **WHEN** the list holds the route `spring-sale` of `go.acme.com`
- **THEN** its row shows `go.acme.com/spring-sale` in one column headed Route, and there is no Domain column

#### Scenario: Same path on two domains
- **WHEN** the list holds `sale` of `go.acme.com` and `sale` of `links.acme.com`
- **THEN** the two links have different names

#### Scenario: Domain unknown
- **WHEN** a route has a path but no domain
- **THEN** its row shows the path alone, without a leading slash

#### Scenario: Route unknown
- **WHEN** a route has neither a path nor a domain
- **THEN** its row shows "Unknown route"

#### Scenario: Phone
- **WHEN** a member views the list on a 360px-wide viewport
- **THEN** each route shows its address once beside its clicks, and the page does not scroll sideways

## MODIFIED Requirements

### Requirement: Clickstream search finds the shown address
The Clickstream search SHALL match the route's address as it is shown, in addition to the destination, city and country, and SHALL ignore letter case. It SHALL match a country by its name, by its code, and by the place as it is shown.

#### Scenario: Search across the slash
- **WHEN** a member searches for `go.acme.com/spring`
- **THEN** events of `go.acme.com/spring-sale` are listed

#### Scenario: Search by one part
- **WHEN** a member searches for `spring-sale` or for `go.acme.com`
- **THEN** events of `go.acme.com/spring-sale` are listed

#### Scenario: Search by country
- **WHEN** a member searches for `germany`, `DE` or `Germany, Ber`
- **THEN** an event shown as "Germany, Berlin" is listed
