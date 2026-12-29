# click-recording Specification

## ADDED Requirements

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
