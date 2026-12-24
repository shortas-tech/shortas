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
