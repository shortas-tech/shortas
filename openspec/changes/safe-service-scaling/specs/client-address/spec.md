# Spec Delta

## ADDED Requirements

### Requirement: Address from the PROXY protocol
When the PROXY protocol is turned on, the redirect service SHALL take the client address of a connection from a trusted proxy from its PROXY header, version 1 or 2, on both its HTTP and HTTPS ports. That address SHALL then be treated like the address of a direct connection, including for forwarded addresses in headers.

#### Scenario: Visitor behind a TCP load balancer
- **GIVEN** the PROXY protocol is on and the load balancer is a trusted proxy
- **WHEN** a visitor at `198.51.100.20` opens a link over HTTPS through it
- **THEN** the click is stored with `198.51.100.20` and that address's country

#### Scenario: Visitor forges a header as well
- **WHEN** that visitor also sends `X-Forwarded-For: 8.8.4.4`
- **THEN** the client address is still `198.51.100.20`

#### Scenario: Load balancer checks the service itself
- **WHEN** a trusted proxy connects with a version 2 header that marks the connection as its own
- **THEN** the client address is the proxy's

### Requirement: Broken PROXY headers are refused
When the PROXY protocol is turned on, a connection from a trusted proxy that doesn't start with a complete, valid PROXY header within the handshake time limit SHALL be closed without an answer.

#### Scenario: Header missing
- **WHEN** a trusted proxy connects and sends a request without a PROXY header
- **THEN** the connection is closed, no click is recorded, and a metric counts it

#### Scenario: Header never completed
- **WHEN** a trusted proxy sends the first half of a header and then nothing
- **THEN** the connection is closed when the time limit is reached, and other connections are not delayed

### Requirement: PROXY headers from others are not believed
A PROXY header SHALL be believed only when the PROXY protocol is turned on and the connection comes from a trusted proxy. The service SHALL refuse to start with the PROXY protocol on and no trusted proxies.

#### Scenario: Visitor sends a PROXY header
- **WHEN** a client that is not a trusted proxy starts its connection with a PROXY header that names another address
- **THEN** no click is recorded from the named address

#### Scenario: Direct connection
- **GIVEN** the PROXY protocol is on
- **WHEN** a client that is not a trusted proxy connects without a PROXY header
- **THEN** it is served, and its address is that of the connection

#### Scenario: Turned off
- **GIVEN** the PROXY protocol is not configured, as on AWS
- **WHEN** a trusted proxy starts its connection with a PROXY header
- **THEN** the header is not believed

#### Scenario: No trusted proxies
- **WHEN** the service starts with the PROXY protocol on and an empty list of trusted proxies
- **THEN** it stops with an error that names both settings
