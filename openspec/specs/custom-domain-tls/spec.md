# custom-domain-tls Specification

## Purpose

Lets visitors reach short links and other router endpoints over HTTPS on custom domains, using the certificate issued for each domain.

## Requirements

### Requirement: Certificate selection by server name
The router SHALL present the stored certificate that matches the server name requested in the TLS handshake. Matching SHALL be case-insensitive.

#### Scenario: Domain with a certificate
- **WHEN** a client connects over HTTPS to a domain that has a stored, valid certificate
- **THEN** the router presents that domain's certificate

#### Scenario: Mixed-case server name
- **WHEN** a client requests `Go.Example.com` and a certificate is stored for `go.example.com`
- **THEN** the router presents the certificate for `go.example.com`

### Requirement: Fallback certificate
The router SHALL present a fallback certificate when no usable certificate matches. Without a configured fallback it SHALL generate a self-signed one at startup.

#### Scenario: Unknown domain
- **WHEN** a client connects to a domain with no stored certificate
- **THEN** the router presents the fallback certificate

#### Scenario: Nothing configured
- **WHEN** the router starts without a configured fallback certificate
- **THEN** HTTPS starts with a generated certificate

#### Scenario: Configured fallback unusable
- **WHEN** the configured fallback cannot be read or parsed
- **THEN** startup fails with an error naming the file

#### Scenario: No server name
- **WHEN** a client connects without a server name
- **THEN** the router presents the fallback certificate

#### Scenario: Malformed stored certificate
- **WHEN** the stored certificate or key for a domain cannot be parsed
- **THEN** the router presents the fallback certificate and records an error naming the domain

### Requirement: Certificate changes apply without a restart
The router SHALL start using an issued, renewed or deleted certificate within 60 seconds of a delivered change notification, and within the configured cache lifetime if the notification is lost.

#### Scenario: First certificate issued
- **WHEN** a certificate is stored for a domain that previously received the fallback
- **THEN** new handshakes for that domain receive the new certificate within 60 seconds

#### Scenario: Certificate renewed
- **WHEN** a certificate is replaced
- **THEN** new handshakes receive the replacement within 60 seconds

#### Scenario: Notification lost
- **WHEN** a certificate is replaced and the notification is not delivered
- **THEN** new handshakes receive the replacement once the cache lifetime passes

### Requirement: One current certificate per domain
Storing a certificate for a domain SHALL replace the previous one and keep its owner. If several exist, the one that expires last SHALL be used.

#### Scenario: Renewal
- **WHEN** a certificate is stored for a domain that already has one
- **THEN** lookups return the new certificate and the owner is unchanged

#### Scenario: Existing duplicates
- **WHEN** a domain already has two stored certificates
- **THEN** lookups return the one that expires last

#### Scenario: Deletion with duplicates
- **WHEN** a domain's certificate is deleted
- **THEN** no certificate remains for that domain

### Requirement: Certificates due for renewal are found
The system SHALL list a domain as expiring when its current certificate expires before the requested time.

#### Scenario: Expiring soon
- **WHEN** a domain's current certificate expires before the requested time
- **THEN** the domain is listed, including when its expiry was stored by an earlier version

#### Scenario: Already renewed
- **WHEN** a domain has an older expiring row and a current certificate that expires later
- **THEN** the domain is not listed

### Requirement: Certificate store failure
The router SHALL continue to accept HTTPS connections when the certificate store is unavailable.

#### Scenario: Store down with a cached certificate
- **WHEN** the store is unavailable and the domain's certificate is cached and unexpired
- **THEN** the router presents the cached certificate

#### Scenario: Store down without a cached certificate
- **WHEN** the store is unavailable and the domain's certificate is not cached
- **THEN** the router presents the fallback certificate and other connections are unaffected

### Requirement: Bounded certificate lookups
The router SHALL limit the cost of handshakes for names it does not serve.

#### Scenario: Flood of unknown names
- **WHEN** many handshakes request distinct unknown names
- **THEN** cache size and concurrent store lookups stay within configured limits

### Requirement: Certificate results are reported
When a certificate for a domain is issued or renewed, the system SHALL report that with the time it expires. When it gives up an order, it SHALL report that issuing failed. A report that can't be delivered SHALL NOT stop or undo the issuing.

#### Scenario: First certificate
- **WHEN** a certificate for `go.example.com` is issued and stored
- **THEN** it is reported as issued, with its expiry time

#### Scenario: Order given up
- **WHEN** the certificate authority refuses `go.example.com` and its order is given up
- **THEN** issuing is reported as failed for that domain

#### Scenario: Message broker unavailable
- **WHEN** a certificate is issued while reports can't be delivered
- **THEN** the certificate is stored and served as usual

### Requirement: Certificate reports are repeated
After every check that finds a domain verified, the system SHALL report the certificate the domain already has. A lost report SHALL therefore be made up for without anyone acting.

#### Scenario: Report lost
- **GIVEN** a certificate whose report was lost
- **WHEN** the domain is next checked and found verified
- **THEN** its certificate is reported again and shown to the owner as valid

#### Scenario: Domain added again
- **GIVEN** a removed domain whose certificate is still stored
- **WHEN** the domain is added again and verified
- **THEN** its certificate is reported without a new one being ordered

### Requirement: Domain responses carry the certificate state
The Management API SHALL return a certificate state with each verified domain that isn't shared: `valid` or `expired` by the last reported expiry time, otherwise `failed` if a failure was reported, otherwise `issuing`. The expiry time SHALL be included when known. Other domains SHALL carry no state.

#### Scenario: Just verified
- **WHEN** a domain is verified and nothing was reported about its certificate
- **THEN** its state is `issuing`

#### Scenario: Issued after a failure
- **WHEN** issuing failed for a domain and a certificate is issued later
- **THEN** its state is `valid`, with the expiry time

#### Scenario: Renewal fails in time
- **WHEN** a renewal fails while the current certificate is valid for another 20 days
- **THEN** the state stays `valid`

#### Scenario: Certificate runs out
- **WHEN** the last reported expiry time passes without a new certificate
- **THEN** the state is `expired`, without another report

#### Scenario: Not verified or shared
- **WHEN** a domain isn't verified, or is a shared one
- **THEN** the response carries no certificate state

### Requirement: Certificate state needs no other service
The Management API SHALL answer requests for domains from its own data. It SHALL NOT ask another service for the certificate state.

#### Scenario: Router's API is down
- **WHEN** a user lists their domains while the router's API and Cert Bot are unavailable
- **THEN** the domains are returned as fast as usual, each with the state last reported

### Requirement: Owner sees when the certificate is missing
On the Domains page, a verified domain whose certificate isn't valid SHALL show so next to its status, and say what it means for visitors. For `failed` and `expired` it SHALL also say that the system keeps trying and what the owner can check. A valid certificate SHALL NOT be mentioned.

#### Scenario: Being issued
- **WHEN** the owner opens Domains right after `go.example.com` was verified
- **THEN** it shows "Verified" and "Issuing certificate", and says that links open without a browser warning once the certificate is ready

#### Scenario: Failed
- **WHEN** the state of a domain is `failed`
- **THEN** it shows "No certificate", and says that a CAA record, if there is one, must allow `letsencrypt.org`

#### Scenario: Expired
- **WHEN** the state of a domain is `expired`
- **THEN** it shows "Certificate expired" with the same advice

#### Scenario: Valid
- **WHEN** the state of a domain is `valid`
- **THEN** the page shows "Verified" and nothing about the certificate

### Requirement: Certificate state updates by itself
While a domain on the Domains page is `issuing`, the page SHALL refresh the states at least every 15 seconds without a reload and without disturbing what the owner is doing there.

#### Scenario: Certificate arrives
- **GIVEN** the owner has the Domains page open with a domain that shows "Issuing certificate"
- **WHEN** the certificate is reported as issued
- **THEN** the label disappears within 15 seconds

#### Scenario: Nothing being issued
- **WHEN** no domain is `issuing`
- **THEN** the page doesn't refresh by itself
