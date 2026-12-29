# click-sessions Specification

## Purpose
Defines when a click starts a session, and how clicks are recorded while the session store is unavailable, so that the Sessions figure can be trusted.

## ADDED Requirements

### Requirement: Sessions follow the time of the clicks
A click SHALL start a session when the same visitor made no click on the same link in the 30 minutes before it, measured between the times of the clicks. Any other click SHALL belong to the visitor's current session. A visitor is an IP address on a link.

#### Scenario: Return within the window
- **WHEN** a visitor opens a link at 10:00, 10:20 and 10:45
- **THEN** the three clicks are one session, started by the first

#### Scenario: Return after the window
- **WHEN** a visitor opens a link at 10:00 and at 10:31
- **THEN** each click starts a session

#### Scenario: Two links
- **WHEN** a visitor opens two links within a minute
- **THEN** each link has one session

#### Scenario: A click arrives out of order
- **GIVEN** a visitor's click at 10:05 that started a session
- **WHEN** their click at 10:04 is tracked after it
- **THEN** it belongs to that session and starts none

### Requirement: Sessions don't depend on when clicks are tracked
Sessions SHALL be the same whether clicks are tracked at once or later, if tracking paused for no longer than 30 minutes. After a longer pause, a returning visitor MAY be counted as a new session, but clicks more than 30 minutes apart SHALL NOT become one session.

#### Scenario: Catching up
- **GIVEN** a visitor who opened a link at 9:00, 10:00 and 11:00 while tracking was stopped
- **WHEN** the clicks are tracked within one second at 12:00
- **THEN** they are three sessions

#### Scenario: Short pause
- **GIVEN** a visitor who opened a link at 10:00, and tracking that stops from 10:05 to 10:35
- **WHEN** their click at 10:25 is tracked at 10:35
- **THEN** it belongs to the session of 10:00

### Requirement: A repeated click keeps its session
When the click that started a visitor's latest session is tracked again, it SHALL again be recorded as the start of that session.

#### Scenario: Crash before publishing
- **GIVEN** a tracker that is killed after it looked up the sessions of a batch and before it published the clicks
- **WHEN** the batch is tracked again
- **THEN** the first clicks of new visitors are recorded as starting a session

### Requirement: Clicks are recorded without the session store
While the session store is unavailable or too slow, clicks SHALL be recorded without a session. Looking for sessions SHALL delay a batch by at most half a second, and SHALL be left out for a while after repeated failures. Clicks recorded without a session for this reason SHALL be counted.

#### Scenario: The store hangs
- **GIVEN** clicks arriving at 2,000 per second
- **WHEN** the session store stops answering for a minute
- **THEN** every click is recorded, the reader's lag stays below 5 seconds, and a metric shows how many clicks have no session

#### Scenario: The store is back
- **WHEN** the session store answers again, at the same address, after a restart or from another server
- **THEN** clicks have sessions again within 10 seconds, without restarting the tracker

#### Scenario: A click without an address
- **WHEN** a click has no IP address or no link
- **THEN** it is recorded without a session and not counted as a failure
