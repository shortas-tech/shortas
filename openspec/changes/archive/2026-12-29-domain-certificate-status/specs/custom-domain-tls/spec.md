# Spec Delta

## ADDED Requirements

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
