# Spec Delta

## ADDED Requirements

### Requirement: Raw click history is kept for 6 months
Individual clicks SHALL be kept for 6 months after they were made, and SHALL be deleted within two weeks after that. Aggregated statistics SHALL remain available after the raw clicks behind them are deleted.

#### Scenario: Clicks within the period
- **WHEN** a user lists a route's clicks from 5 months ago
- **THEN** those clicks are returned

#### Scenario: Clicks after the period
- **WHEN** a click was made 6 months and two weeks ago
- **THEN** it is no longer stored

#### Scenario: Old totals survive
- **WHEN** a route's raw clicks from 7 months ago have been deleted
- **THEN** its daily totals for that month are still reported

## MODIFIED Requirements

### Requirement: Raw clicks are listed newest first
The click list SHALL return a route's or workspace's individual clicks ordered from newest to oldest, page by page. The time to list a workspace's newest clicks SHALL NOT grow in proportion to the number of clicks it has.

#### Scenario: Paging through clicks
- **WHEN** a workspace has 120 clicks and the list is requested 50 at a time
- **THEN** the first page holds the 50 newest clicks and the third page the 20 oldest

#### Scenario: Busy workspace
- **WHEN** the newest 100 clicks of the last 24 hours are listed for a workspace with 10 million clicks spread over 30 days
- **THEN** fewer than 1 million stored clicks are read to answer

#### Scenario: Busy workspace over 30 days
- **WHEN** the newest 100 clicks of the last 30 days are listed for that workspace, and more than 100 of them were made in the last 24 hours
- **THEN** fewer than 1 million stored clicks are read to answer

#### Scenario: Few recent clicks
- **WHEN** a workspace has 11 clicks in the last 30 days, 2 of them in the last 24 hours, and the last 30 days are listed
- **THEN** all 11 clicks are returned, newest first

## REMOVED Requirements

### Requirement: Raw click history is kept for 13 months
**Reason**: Clicks contain full IP addresses and take disk space, and nothing in the product needs single clicks older than 90 days.
**Migration**: "Raw click history is kept for 6 months" replaces it. Comparisons with the previous year use the statistics, which are kept without limit.
