# hetzner-operations Specification

## Purpose
Defines how the Hetzner environment is created, extended, released, watched, backed up and restored, and which failures it survives, so that one person can run it and customers can rely on it.

## ADDED Requirements

### Requirement: Failures survived at each stage
With one server, the environment MAY be offline until a failed server is back or replaced. With three servers, the loss of any one SHALL NOT need a person: redirects SHALL work again within 1 minute, and everything else within 10 minutes. No paying customer SHALL be accepted before three servers have passed the failure tests.

#### Scenario: A server is switched off
- **GIVEN** three servers under load
- **WHEN** one of them is switched off
- **THEN** redirects work again within 1 minute, the dashboard, sign-in, link search and statistics within 10 minutes, and nobody had to act

#### Scenario: The server comes back
- **WHEN** the switched-off server starts again
- **THEN** its databases catch up by themselves, and an alert stays open until every copy is complete

### Requirement: Clicks survive failures and spikes
A click whose visitor was redirected SHALL be stored in analytics although a server, a database or a reader fails afterwards, except for clicks that a failed copy of Click Router still held and data that existed only on destroyed disks. When capacity is short, statistics SHALL fall behind before redirects slow down.

#### Scenario: Spike
- **WHEN** traffic rises from 100 to 10,000 clicks per second within seconds and stays there for ten minutes
- **THEN** redirects stay below 100 ms at the 99th percentile inside the cluster, no click is lost, and statistics catch up afterwards

#### Scenario: Analytics database stopped
- **WHEN** ClickHouse is stopped for an hour under load
- **THEN** redirects are not affected, and every click of that hour is stored once it is back

### Requirement: Growth without rebuilding
The environment SHALL grow from one server to three while short links stay online, without changing a public address, moving data to a new installation or losing a click. It SHALL NOT be run with two servers other than while a third is being added or replaced.

#### Scenario: Two servers are added
- **GIVEN** one server with data and traffic
- **WHEN** two servers are added
- **THEN** every database ends up with its copies on different servers, no click is lost, and DNS records stay as they were

#### Scenario: A step fails
- **WHEN** a new copy of a database doesn't become complete
- **THEN** the existing copy keeps serving, and the extension can be stopped there

### Requirement: Created from the repository
The environment SHALL be created from files in the repository, apart from ordering servers and entering secrets. Setting up a server again SHALL change nothing. The same files SHALL be able to create a separate copy for rehearsals, which can't reach the real environment's data, backups or DNS.

#### Scenario: Setup repeated
- **WHEN** the setup of a server is run a second time
- **THEN** it reports no changes, and running services aren't interrupted

#### Scenario: Rehearsal
- **WHEN** a copy is created on temporary servers and deleted again
- **THEN** the real environment has not changed

### Requirement: Closed to the internet
Only short links, the public names of Shortas, and administration by key SHALL be reachable from the internet. Databases, internal APIs, metrics, dashboards of operators and the cluster's own API SHALL NOT be. Traffic between servers SHALL be encrypted.

#### Scenario: Scan from outside
- **WHEN** all ports of a server are scanned from the internet
- **THEN** only administration by key answers, and connections past the load balancers are refused

#### Scenario: Forged visitor address
- **WHEN** somebody connects with a PROXY protocol header of their own
- **THEN** the click is recorded with their real address, or refused

### Requirement: Releases are started by a person
A release SHALL be started by a person in GitHub, for a commit on `main` whose images are published. It SHALL show the changes, and change nothing until a person starts it again for exactly those changes. Nothing SHALL be deployed because of a merge. Without GitHub, a person SHALL still be able to go back to the previous version.

#### Scenario: Merge
- **WHEN** a pull request is merged
- **THEN** the environment stays as it is

#### Scenario: Not approved
- **WHEN** the changes of a release are shown and nobody starts it again for them
- **THEN** the environment stays as it is

#### Scenario: Something changed in between
- **WHEN** a release is started for changes that aren't the ones shown any more
- **THEN** the server refuses it, and the environment stays as it is

#### Scenario: Private repository
- **WHEN** the repository and its images are private
- **THEN** servers still download both, with logins that can only read

#### Scenario: Commit outside main
- **WHEN** a release is started for a commit that isn't on `main`
- **THEN** the server refuses it

#### Scenario: Image missing
- **WHEN** an image of the commit isn't published
- **THEN** the release names it and stops, and nothing has changed

### Requirement: GitHub can only release
What GitHub holds SHALL allow showing changes and releasing, and nothing else. Releasing SHALL need the ID of changes that were shown before. Only workflows on `main` SHALL be able to use its keys. Secrets and addresses of servers SHALL NOT appear in the output of a workflow.

#### Scenario: Key misused
- **WHEN** somebody uses GitHub's key to open a shell, read a secret or reach a database
- **THEN** the server refuses it

#### Scenario: Connection breaks
- **WHEN** GitHub loses its connection during a release
- **THEN** the release finishes or goes back by itself, and its result can be read afterwards

### Requirement: Releases don't interrupt and go back by themselves
A release SHALL lose no click and fail no redirect, also with one server. Migrations SHALL run first; if one fails, no service SHALL change. If a service doesn't become healthy, all services SHALL return to the previous version.

#### Scenario: Release under load
- **WHEN** a commit is released while visitors open links
- **THEN** every visitor is redirected and every click is stored

#### Scenario: Broken migration
- **WHEN** a migration fails
- **THEN** the services keep running the previous version, and the release says which migration failed

#### Scenario: Service doesn't start
- **WHEN** a service of the new version doesn't become healthy within its time limit
- **THEN** all services run the previous version again, and the release reports a failure

### Requirement: Secrets stay secret and recoverable
Secrets SHALL be in the repository only in encrypted form. A check SHALL refuse unencrypted ones. What is needed to decrypt them and to restore the cluster SHALL be kept in two places outside it.

#### Scenario: Unencrypted secret
- **WHEN** a file of secrets is proposed without encryption
- **THEN** the check on GitHub fails

#### Scenario: Cluster is gone
- **WHEN** no server exists any more
- **THEN** everything needed to create the environment again is available from the repository, the backups and one of the two places

### Requirement: Backups outside the location
PostgreSQL and MongoDB SHALL be restorable to any moment of the last 7 days up to 10 minutes before a failure, statistics and images to the last night. Backups SHALL be kept in another location than the servers, and the credentials of services SHALL NOT be able to delete them. Deleted data SHALL be gone from every backup after 14 days, as the privacy policy promises. A backup that is overdue or failed SHALL raise an alert.

#### Scenario: Data deleted by mistake
- **WHEN** links were deleted by mistake an hour ago
- **THEN** they can be restored as they were just before

#### Scenario: Customer's data is deleted
- **WHEN** 14 days have passed since a customer's data was deleted
- **THEN** no backup contains it any more, including files the bucket keeps after their deletion

#### Scenario: Backup stops working
- **WHEN** no new backup of a database has arrived for longer than planned
- **THEN** an alert names the database

### Requirement: Rebuilding is rehearsed
Before anything is public, and at least every six months after that, the environment SHALL be rebuilt from backups alone, on other servers. The runbook SHALL record how long it took.

#### Scenario: Rebuild
- **WHEN** the environment is rebuilt from the backups
- **THEN** links redirect, customers can sign in, certificates and statistics are there, and customers' domains need no new TXT record

### Requirement: Search rebuilds itself
When the search index is missing or empty, the Management API SHALL fill it from its database without a person acting. Links that change meanwhile SHALL end up in the index as they are at the end. Everything but link search SHALL keep working.

#### Scenario: Search starts empty
- **WHEN** Elasticsearch starts without data while 100,000 links exist
- **THEN** all of them can be found within 10 minutes

#### Scenario: Link changed during the rebuild
- **WHEN** a link is renamed or deleted while the index is being filled
- **THEN** search finds it by its new name, or no longer

#### Scenario: Two copies of the API
- **WHEN** the index is lost while two copies of the Management API run
- **THEN** one of them fills it

### Requirement: Problems are reported from inside and outside
A person SHALL be told within 5 minutes when redirects or the API can't be reached, also when the whole cluster is gone, and before disks, memory or load balancer connections run out. Every alert SHALL have an entry in the runbook that says what to do.

#### Scenario: Cluster is gone
- **WHEN** all servers are switched off
- **THEN** a check outside Hetzner reports it within 5 minutes

#### Scenario: Reader falls behind
- **WHEN** clicks wait longer than 5 minutes to be stored
- **THEN** an alert names the reader

#### Scenario: Alerting itself fails
- **WHEN** the monitoring in the cluster stops
- **THEN** the service outside reports that its regular sign of life is missing
