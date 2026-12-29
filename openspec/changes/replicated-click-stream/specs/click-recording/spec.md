# click-recording Specification

## ADDED Requirements

### Requirement: Short stream outages lose no clicks
Click Router SHALL hold clicks while the event stream doesn't confirm them, for at least 10 seconds at 10,000 clicks a second, and publish them once it does again. Clicks that Click Router holds when it is killed MAY be lost.

#### Scenario: A stream server is lost
- **GIVEN** a NATS environment with three servers and three copies of each stream
- **WHEN** the server that leads the click stream is killed while clicks keep arriving
- **THEN** redirects are answered as usual, and every click is stored once the other servers have chosen a new leader

#### Scenario: All stream servers are restarted
- **WHEN** all NATS servers are killed and started again, with a backlog that was not read yet
- **THEN** every confirmed click is still in the stream and is stored

### Requirement: Unread clicks are measurable
On NATS and Kinesis, each reader SHALL report the age of the oldest click it has not handled yet. On NATS, clicks that the stream deleted before they were read SHALL be counted.

#### Scenario: Storage is unavailable
- **WHEN** analytics storage is unavailable for an hour
- **THEN** the reported age grows to about an hour, and returns to near zero once the reader has caught up

#### Scenario: The stream was full
- **WHEN** a NATS stream deleted clicks that a reader had not read
- **THEN** the reader continues with the oldest click left, and a metric shows how many are missing

### Requirement: Event stream is NATS or Kinesis
Each environment SHALL carry clicks and conversions over one event stream service, NATS or Kinesis, chosen by configuration. Environments that do not choose SHALL use NATS.

#### Scenario: Kinesis environment
- **GIVEN** an environment configured for Kinesis
- **WHEN** a visitor opens a link and a conversion is reported for that click
- **THEN** the click and the attributed conversion are both stored in analytics

#### Scenario: NATS environment
- **GIVEN** an environment that does not choose, and an empty NATS server
- **WHEN** the services start in any order, a visitor opens a link and a conversion is reported for that click
- **THEN** the streams are created, and the click and the attributed conversion are both stored in analytics

## REMOVED Requirements

### Requirement: Event stream chosen by configuration
**Reason**: Fluvio is removed; it kept each click on one server only.
**Migration**: Replaced by "Event stream is NATS or Kinesis". There is no production environment on Fluvio.

## MODIFIED Requirements

### Requirement: One active reader per stream
At most one instance of a click reader SHALL read a stream at a time. When it stops or crashes, another instance SHALL take over from the last recorded position within one minute.

#### Scenario: Instances overlap during a deploy
- **WHEN** a new tracker starts while the old one is still running
- **THEN** the new one waits, and no click is stored twice because of the overlap

#### Scenario: Reader crashes
- **WHEN** the active reader is killed and another instance is running
- **THEN** the other one continues from the last recorded position within one minute

#### Scenario: Stalled reader resumes
- **WHEN** a reader that lost its turn tries to record its position
- **THEN** the position is refused and the reader stops reading

### Requirement: Store outages do not lose clicks
Clicks SHALL be recorded after an outage of analytics storage or of a reader that is shorter than the stream's retention period, as long as they fit into the stream's size limit.

#### Scenario: Storage down for hours
- **GIVEN** analytics storage is unavailable for six hours while links are being opened
- **WHEN** it becomes available again
- **THEN** every click accepted by the stream during the outage is stored

### Requirement: Uncertain publishes are repeated
When the outcome of publishing a click is unknown, the click SHALL be published again, so it MAY be stored twice. Records that the stream confirmed SHALL NOT be published again.

#### Scenario: Part of a batch refused
- **WHEN** the stream accepts some records of a batch and refuses the rest
- **THEN** only the refused records are published again, and the retry is counted

#### Scenario: Answer lost
- **WHEN** the connection breaks before the stream answers
- **THEN** the batch is published again and no click in it is lost
