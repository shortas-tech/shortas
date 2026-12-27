# aws-service-runtime Specification

## Purpose
Lets every Shortas service run on AWS against managed stores, with the same behavior as elsewhere, no stored AWS keys, and no silent fallback to local defaults.

## Requirements

### Requirement: Services use managed stores on AWS
On AWS, services SHALL keep routes, certificates, user settings, conversion definitions, domains, link checks and certificate orders in DynamoDB. They SHALL NOT need MongoDB, Fluvio, Keycloak or MinIO.

#### Scenario: Link created and followed
- **GIVEN** an AWS environment without MongoDB or Fluvio
- **WHEN** a user creates a link and a visitor opens it
- **THEN** the visitor is redirected and the click appears in the link's analytics

#### Scenario: Conditional link
- **WHEN** a link with a country rule is created and opened from a matching country
- **THEN** the visitor is sent to the rule's destination

### Requirement: Certificate challenges are answered on AWS
On AWS, the router SHALL answer an ACME HTTP-01 challenge for a domain while its certificate is being issued, and SHALL stop answering it once the challenge is deleted.

#### Scenario: Challenge requested
- **GIVEN** a challenge stored for `go.example.com`
- **WHEN** the certificate authority requests its token over HTTP
- **THEN** the router answers with the key authorization

#### Scenario: Challenge deleted
- **WHEN** the challenge has been deleted and its token is requested again
- **THEN** the router does not answer with the key authorization

### Requirement: AWS credentials come from the task role
On AWS, services SHALL use the credentials of the role they run under. They SHALL NOT need an AWS access key in their configuration.

#### Scenario: No keys configured
- **GIVEN** a service with no AWS access key in its settings or environment
- **WHEN** it runs under a role allowed to use its tables, streams and buckets
- **THEN** it reads and writes them

### Requirement: Encrypted store connections
On AWS, connections to Redis, RabbitMQ and route search SHALL be encrypted, and a server certificate that is not trusted SHALL be refused.

#### Scenario: Redis over TLS
- **WHEN** the tracker is given a `rediss://` address of a server with a trusted certificate
- **THEN** it connects and detects sessions

#### Scenario: Untrusted certificate
- **WHEN** the server presents a certificate that is not trusted
- **THEN** the connection fails with an error naming the store

### Requirement: Missing settings stop a service on AWS
On AWS, a service SHALL stop at startup when a setting it needs is missing or empty, with an error that names the setting. It SHALL NOT use a value meant for local development.

#### Scenario: Table name missing
- **WHEN** the router API starts on AWS without a routes table name
- **THEN** it stops with an error naming that setting

#### Scenario: Stream name missing
- **WHEN** the tracker starts on AWS without a stream name
- **THEN** it stops with an error naming that setting, and reads no other stream

### Requirement: Route search on AWS
Route search SHALL give the same results on Amazon OpenSearch as on Elasticsearch. A failed search or index update SHALL be recorded as an error.

#### Scenario: Search by destination
- **GIVEN** a route to `https://example.com/spring-sale` in an AWS environment
- **WHEN** a member of its workspace searches for `spring`
- **THEN** the route is found

#### Scenario: Index update refused
- **WHEN** the search service refuses an index update
- **THEN** an error naming the route is logged, and the route itself is saved
