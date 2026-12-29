# custom-domain-verification Specification

## ADDED Requirements

### Requirement: Target name for custom domains
An operator SHALL be able to set a target name: a name whose addresses are those of the service, for custom domains to point at. The DNS configuration response SHALL include it, without surrounding spaces and without a trailing dot. When none is set, the response SHALL carry no target name.

#### Scenario: Target name set
- **WHEN** the target name is set to `links.example.net.` and the DNS configuration is read
- **THEN** it includes the target name `links.example.net` along with the allowed addresses

#### Scenario: No target name
- **WHEN** the target name is empty or not set
- **THEN** the service starts, and the DNS configuration has the allowed addresses and no target name

### Requirement: Owner is shown how to point the domain
When there is a target name, the dashboard's DNS instructions SHALL recommend a CNAME record from the domain to the target name. When there is none, they SHALL show the A record, and the AAAA record if IPv6 is configured, as the records to create. Each value SHALL have a control that copies it.

#### Scenario: Subdomain
- **WHEN** the target name is `links.example.net` and the owner opens the DNS instructions of `go.example.com`
- **THEN** the dashboard shows a CNAME record from `go.example.com` to `links.example.net`, and copies exactly `links.example.net`

#### Scenario: No target name
- **WHEN** there is no target name and the owner opens the DNS instructions
- **THEN** the dashboard shows the A record with the allowed addresses and mentions no CNAME

### Requirement: Owner is shown how to point a root domain
When there is a target name, the dashboard's DNS instructions SHALL also say what to do for a root domain, which can't have a CNAME record: use the provider's ALIAS, ANAME or flattened CNAME record with the same target name, and only if the provider has none, an A record with an allowed address.

#### Scenario: Root domain
- **WHEN** the target name is `links.example.net` and the owner opens the DNS instructions of `example.com`
- **THEN** the dashboard says to use ALIAS, ANAME or a flattened CNAME with `links.example.net`, and gives the addresses for an A record in case the provider has none of them

## MODIFIED Requirements

### Requirement: A record check
A domain SHALL pass the A check when at least one of the IPv4 addresses it resolves to is in the configured allowed IPv4 list, whether they come from its own A records or from the name that a CNAME record leads to. Other addresses SHALL NOT cause a failure.

#### Scenario: One allowed address among others
- **WHEN** a domain resolves to one allowed IPv4 address and one other address
- **THEN** the A check passes

#### Scenario: Allowed address through a CNAME
- **WHEN** `go.example.com` has a CNAME record to the target name, whose A record is an allowed address
- **THEN** the A check passes

#### Scenario: CNAME to another service
- **WHEN** a domain has a CNAME record to a name whose addresses are all outside the allowed list
- **THEN** verification fails with reason `a_record_invalid`

#### Scenario: No A records
- **WHEN** a domain has no A records
- **THEN** verification fails with reason `a_record_missing`

#### Scenario: Only other addresses
- **WHEN** none of a domain's A records is in the allowed list
- **THEN** verification fails with reason `a_record_invalid`
