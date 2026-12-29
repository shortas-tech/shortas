# client-address Specification

## Purpose

Decides which address a request to the redirect service came from, believing forwarded addresses only from proxies the operator trusts, so stored clicks, countries and rate limits cannot be steered by a client.

## Requirements

### Requirement: Forwarded addresses are believed only from trusted proxies
The system SHALL take a request's client address from the connection, unless the connection comes from a configured trusted proxy. In that case, it SHALL use the address that proxy forwarded. It SHALL keep stepping back through forwarded addresses only while each address it reached is also a trusted proxy. An address forwarded by a client that is not a trusted proxy SHALL be ignored.

#### Scenario: Direct client forges the header
- **WHEN** a client that is not a trusted proxy connects from `203.0.113.7` and sends `X-Forwarded-For: 8.8.4.4`
- **THEN** the client address is `203.0.113.7`

#### Scenario: Behind a trusted load balancer
- **WHEN** a trusted load balancer connects and forwards `X-Forwarded-For: 8.8.4.4, 198.51.100.20`, where it appended `198.51.100.20` itself
- **THEN** the client address is `198.51.100.20`, and the client-supplied `8.8.4.4` is ignored

#### Scenario: Chain of trusted proxies
- **WHEN** a request passes the client `198.51.100.20`, then trusted proxy `10.1.2.3`, then trusted proxy `10.1.4.5`, and arrives with `X-Forwarded-For: 198.51.100.20, 10.1.2.3`
- **THEN** the client address is `198.51.100.20`

#### Scenario: No trusted proxies configured
- **WHEN** no trusted proxies are configured and a request carries `X-Forwarded-For`
- **THEN** the client address is the connection's address

### Requirement: One client address for clicks and conversions
Clicks and conversion events SHALL determine the client address the same way, from one trusted-proxy setting. For a click, that address SHALL be the one stored with the click, the one its country is detected from, and the one conditional routing rules on country evaluate.

#### Scenario: Forged header on a click
- **WHEN** a client connecting directly from a German address sends a click with `X-Forwarded-For` naming a Japanese address
- **THEN** the click is stored with the German address and country, and a rule for Japanese visitors does not match

#### Scenario: Same setting for both
- **WHEN** an operator lists a network as trusted
- **THEN** forwarded addresses from that network are believed for clicks and for conversion rate limits alike

### Requirement: Debug address only on routes that allow it
A request MAY override its client address with a debug address only on a route whose owner enabled debugging. On every other route, the debug address SHALL be ignored.

#### Scenario: Debug not allowed
- **WHEN** a click on a route without debugging enabled carries a debug address
- **THEN** the click's address is determined as if no debug address were sent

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
