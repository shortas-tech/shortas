# Spec Delta

## ADDED Requirements

### Requirement: Event stream chosen by configuration
Each environment SHALL carry clicks and conversions over one event stream service, Fluvio or Kinesis, chosen by configuration. Environments that do not choose SHALL use Fluvio, as before.

#### Scenario: Kinesis environment
- **GIVEN** an environment configured for Kinesis
- **WHEN** a visitor opens a link and a conversion is reported for that click
- **THEN** the click and the attributed conversion are both stored in analytics

#### Scenario: Existing environment
- **GIVEN** a Hetzner environment whose configuration is unchanged
- **WHEN** the services are updated
- **THEN** clicks keep travelling over Fluvio

### Requirement: One active reader per stream
On Kinesis, at most one instance of a click reader SHALL read a stream at a time. When it stops or crashes, another instance SHALL take over from the last recorded position within one minute.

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
On Kinesis, clicks SHALL be recorded after an outage of analytics storage or of a reader that is shorter than the stream's retention period.

#### Scenario: Storage down for hours
- **GIVEN** analytics storage is unavailable for six hours while links are being opened
- **WHEN** it becomes available again
- **THEN** every click accepted by the stream during the outage is stored

### Requirement: Stream capacity can change
On Kinesis, a change in the stream's number of shards SHALL NOT lose clicks, and SHALL NOT reorder one visitor's clicks on a link.

#### Scenario: Stream scales up
- **WHEN** the stream splits its shards while clicks keep arriving
- **THEN** every click is stored

### Requirement: Uncertain publishes are repeated
When the outcome of publishing a click to Kinesis is unknown, the click SHALL be published again, so it MAY be stored twice. Records that Kinesis confirmed SHALL NOT be published again.

#### Scenario: Part of a batch refused
- **WHEN** Kinesis accepts some records of a batch and refuses the rest
- **THEN** only the refused records are published again, and the retry is counted

#### Scenario: Answer lost
- **WHEN** the connection breaks before Kinesis answers
- **THEN** the batch is published again and no click in it is lost
