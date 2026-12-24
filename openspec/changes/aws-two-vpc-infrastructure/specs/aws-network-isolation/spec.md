# Spec Delta

## Purpose

Keeps data stores and internal services on AWS out of reach of the internet, and limits what a compromised public service could connect to.

## ADDED Requirements

### Requirement: Separate front and backend networks
Each AWS environment SHALL have a front network and a backend network. Click Router, `pages` and the Management API SHALL run in the front. All other services and all data stores that run in a network SHALL be in the backend.

#### Scenario: Service placement
- **WHEN** an environment's running services are listed
- **THEN** only Click Router, `pages` and the Management API are in the front network

### Requirement: No public entry to the backend
Nothing in the backend network SHALL have a public address or accept connections from the internet. Backend services MAY open connections to the internet.

#### Scenario: Backend resources inspected
- **WHEN** the backend's load balancers, databases, tasks and instances are inspected
- **THEN** none has a public address

#### Scenario: Site icon fetched
- **WHEN** the icon worker fetches a destination's icon from the internet
- **THEN** the request succeeds

### Requirement: Public entry points
From the internet, an environment SHALL accept only HTTP and HTTPS to Click Router, HTTPS to the Management API, and the static sites and images. Other ports SHALL be closed.

#### Scenario: Port scan
- **WHEN** the environment's public addresses are scanned
- **THEN** only ports 80 and 443 answer

#### Scenario: Metrics port
- **WHEN** a client on the internet connects to Click Router's metrics port
- **THEN** the connection is refused or times out

### Requirement: Connections from front to backend
The front SHALL reach only these backend ports: message broker 5671, database 5432, route search 443, Click Router API 5810, Click Aggregator API 5820, Domain Verifier 5830 and Route Verifier 5831. Any other backend address or port SHALL be unreachable from the front.

#### Scenario: Allowed connection
- **WHEN** the Management API saves a route
- **THEN** it reaches Click Router API on port 5810

#### Scenario: ClickHouse from the front
- **WHEN** a front service tries to connect to ClickHouse or Redis
- **THEN** the connection fails

### Requirement: Each connection is limited to its service
Of the front services, Click Router SHALL reach only the message broker, and `pages` SHALL reach nothing in the backend. Only the Management API SHALL reach the internal APIs, the database and route search.

#### Scenario: Click Router tries an internal API
- **WHEN** a process in the Click Router task connects to Click Router API
- **THEN** the connection fails

### Requirement: The backend cannot reach the front
Backend services SHALL NOT be able to open connections into the front network.

#### Scenario: Worker connects to the front
- **WHEN** a process in a backend task connects to the private address of a Management API task
- **THEN** the connection fails
