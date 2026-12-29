# service-replicas Specification

## Purpose
Lets operators add, remove, restart and move copies of a service at any time, without failed requests, lost clicks, or background work that is done twice or forgotten.

## Requirements

### Requirement: Open requests are finished when a service stops
When asked to stop, a service that answers requests SHALL stop accepting connections, finish the requests it has accepted, and exit. It SHALL exit after a configured time limit even if requests are still open.

#### Scenario: Copy removed under load
- **GIVEN** two copies of Click Router behind a load balancer that follows their readiness
- **WHEN** one of them is asked to stop while visitors open links
- **THEN** every visitor is redirected, and the copy exits within its time limit

#### Scenario: Request that never ends
- **WHEN** a service is asked to stop while a client keeps a request open without finishing it
- **THEN** the service exits when the time limit is reached

### Requirement: A stopping service asks for no more traffic
A service that answers requests SHALL report itself ready only from when it accepts requests until it is asked to stop. After that it SHALL report itself not ready, and SHALL keep accepting requests for a configured time so that load balancers can notice. That time MAY be zero.

#### Scenario: Time for the load balancer
- **GIVEN** a service configured to keep accepting for 5 seconds
- **WHEN** it is asked to stop
- **THEN** its readiness check fails at once, and requests that arrive within the 5 seconds are still answered

#### Scenario: Still alive while stopping
- **WHEN** a service is finishing its open requests
- **THEN** its liveness check does not report a failure

### Requirement: Readiness does not depend on shared services
A service's readiness SHALL NOT depend on databases, search, storage or other services that all its copies share. The Management API SHALL report the state of these separately.

#### Scenario: Search is down
- **WHEN** route search is unavailable
- **THEN** every copy of the Management API stays ready, and requests that don't need search are answered

#### Scenario: Operator looks for the cause
- **WHEN** an operator asks the Management API for the state of its dependencies while search is unavailable
- **THEN** the answer names search as failing

### Requirement: Held clicks are published before stopping
When asked to stop, Click Router SHALL publish the clicks it has accepted and not yet published, within its time limit. If it can't, it SHALL log how many were lost.

#### Scenario: Stopped during a burst
- **GIVEN** the event stream is available
- **WHEN** Click Router is stopped while it holds clicks that aren't published
- **THEN** all of them are stored in analytics

#### Scenario: Stream unavailable
- **WHEN** Click Router is stopped while the event stream is unavailable
- **THEN** it exits within its time limit and logs the number of clicks it lost

### Requirement: One copy processes queued changes
At most one copy of the Management API SHALL process the queue of changes for other systems at a time, in the order they were queued. When it stops, another SHALL continue at once; when it crashes or is cut off, within one minute. A copy that can't tell whether it is still the one SHALL NOT start on another change.

#### Scenario: Two copies running
- **GIVEN** two copies of the Management API
- **WHEN** 100 invitations are sent
- **THEN** each one is published to the notification exchange exactly once

#### Scenario: Copy is stopped
- **WHEN** the copy that processes changes is asked to stop
- **THEN** it finishes the change it is working on, and another copy continues with the next one

#### Scenario: Copy is cut off
- **WHEN** the copy that processes changes loses its connection to the database
- **THEN** it starts no other change, and another copy continues within one minute

### Requirement: Interrupted changes are repeated
A change of any kind whose processing was interrupted SHALL be processed again. It MAY therefore take effect twice, but SHALL NOT be forgotten.

#### Scenario: Crash while publishing a notification
- **WHEN** the Management API is killed while it processes a notification
- **THEN** the notification is processed again once a copy runs, without anyone acting

### Requirement: Link icons follow every change
Every change of a link SHALL lead to its icon being fetched or removed once, also when several copies of the icon worker run, or when none ran at the time of the change. The changes of one link SHALL be handled in order.

#### Scenario: Two copies running
- **WHEN** a link is created while two copies of the icon worker run
- **THEN** its icon is fetched once

#### Scenario: No copy running
- **WHEN** a link is created while no icon worker runs, and one is started later
- **THEN** the icon is fetched

#### Scenario: Destination changed twice
- **WHEN** a link's destination changes to a slow site and right afterwards to a fast one
- **THEN** the icon stored in the end is that of the second destination

#### Scenario: Copy killed at work
- **WHEN** the icon worker is killed while it fetches an icon
- **THEN** that icon is fetched again by the next copy

### Requirement: Copies share repeated checks
When several copies of a verifier run, each due check of a domain or link SHALL be made by one of them. If that copy stops before finishing, the check SHALL become due again within 15 minutes.

#### Scenario: Two copies of Domain Verifier
- **GIVEN** 100 domains due for a check and two copies of Domain Verifier
- **WHEN** both look for due domains at the same moment
- **THEN** each domain is checked once and its result published once

#### Scenario: Copy killed during a check
- **WHEN** a verifier is killed after it took a link and before it stored the result
- **THEN** the link is checked again within 15 minutes

#### Scenario: Owner asks for a check
- **WHEN** a domain's owner asks for a check
- **THEN** it is made at once, whether or not a copy has already taken the domain

### Requirement: Changes survive an outage of the message broker
Changes of links, user settings, certificates and conversions that are made while the message broker is unavailable SHALL be accepted, and announced to other services once it is back. After a service that caches these was cut off from the broker, it SHALL NOT use what it cached before.

#### Scenario: Link changed during a restart of the broker
- **WHEN** a link's destination is changed while the broker restarts
- **THEN** the change is accepted, visitors reach the new destination within seconds after the broker is back, and the link's icon is fetched

#### Scenario: Redirect service cut off
- **WHEN** a link is changed while only Click Router has no connection to the broker
- **THEN** visitors reach the new destination within seconds after Click Router is connected again

#### Scenario: Service stopped during the outage
- **WHEN** Click Router API is stopped while the broker is unavailable
- **THEN** it exits within its time limit and logs how many announcements it lost

### Requirement: Check results are not lost
A check of a domain or link SHALL count as done only once the message broker has confirmed its result. Until then the domain or link SHALL be due again, within 15 minutes at the latest. While the broker is known to be unavailable, no repeated checks SHALL be started.

#### Scenario: Unsafe link found while the broker is away
- **GIVEN** a link that leads to an unsafe site
- **WHEN** the broker becomes unavailable during its check
- **THEN** the link is checked again once the broker is back, and is blocked then

#### Scenario: Owner asks for a check of a domain while the broker is away
- **WHEN** a domain is checked at its owner's request and the result can't be published
- **THEN** the domain is checked again once the broker is back, and that result is published
