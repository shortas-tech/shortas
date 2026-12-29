# click-recording Specification

## Purpose

Makes sure every click served by a short link reaches analytics exactly once, whatever the traffic pattern, and that any click the system fails to record is counted rather than silently lost.

## Requirements

### Requirement: Bursts are recorded
The system SHALL record every click of a burst that the event stream can accept. Redirects SHALL NOT wait for the stream.

#### Scenario: Sustained burst
- **WHEN** a router serves 50,000 redirects at about 9,000 a second while the stream is available
- **THEN** all 50,000 clicks are stored in analytics

#### Scenario: Redirects stay fast
- **WHEN** clicks are queued for the stream
- **THEN** redirects are answered without waiting for them to be published

### Requirement: Recording completes when traffic stops
A click accepted by the aggregator SHALL be stored within a few seconds, whether or not more clicks follow.

#### Scenario: End of a burst
- **WHEN** a burst ends and no click follows for ten minutes
- **THEN** every click of the burst is stored within a few seconds of the burst ending

#### Scenario: Next click after a pause
- **WHEN** a click arrives after a pause longer than the store's connection timeout
- **THEN** that click is stored

### Requirement: Readers survive stream errors
A click reader SHALL keep reading after a stream error or an unreadable record, and SHALL NOT report itself healthy while it has stopped reading.

#### Scenario: Unreadable record
- **WHEN** the stream holds a record that cannot be read as a click
- **THEN** it is skipped and counted, and the clicks after it are recorded

#### Scenario: Stream error
- **WHEN** reading the stream fails
- **THEN** the reader reconnects and continues from its last committed position

### Requirement: No clicks lost on restart
A click reader SHALL record its stream position only after the clicks before it are stored or published, and SHALL record every click of a backlog it catches up on. A crash MAY count clicks read since the last recorded position twice; a deliberate stop SHALL NOT lose or repeat clicks.

#### Scenario: Deploy during a burst
- **WHEN** the tracker or the aggregator is stopped and started again while clicks keep arriving
- **THEN** every click is stored exactly once

#### Scenario: Crash during a burst
- **WHEN** the tracker or the aggregator is killed while clicks keep arriving
- **THEN** every click is stored, and only clicks read in the seconds before the kill may be stored twice

#### Scenario: Catching up
- **WHEN** a reader catches up on a backlog of several megabytes
- **THEN** no click in it is skipped

### Requirement: Losses are measurable
The system SHALL count clicks it drops, publishing retries, and records it skips, in metrics for each click service.

#### Scenario: Stream unavailable
- **WHEN** the router's click queue overflows because the stream is unavailable
- **THEN** a metric shows how many clicks were dropped

#### Scenario: Publishing retried
- **WHEN** the tracker fails to publish a click and retries
- **THEN** a metric shows the retry, and the click is published once it succeeds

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

### Requirement: One click never holds up the others
A click that Click Tracker can't process SHALL NOT keep other clicks from being recorded. If finding its place or browser fails in any way, a crash included, the click SHALL be recorded without them. If it can't be published in any form, it SHALL be skipped. Both SHALL be counted. Clicks SHALL be repeated without a limit only while something outside the click is unavailable.

#### Scenario: A click crashes the browser detection
- **GIVEN** a click whose browser text crashes the detection every time
- **WHEN** it is tracked in a batch with 999 others
- **THEN** all 1,000 clicks are recorded, that one without a browser, a metric counts it, and the clicks after the batch are recorded too

#### Scenario: A click can't be published
- **WHEN** the message for one click can't be built or is too large for the stream
- **THEN** it is skipped and counted, and the clicks around it are recorded

#### Scenario: The stream is unavailable
- **WHEN** the event stream refuses clicks for ten minutes
- **THEN** the batch is repeated until the stream accepts it, and none of its clicks is skipped
