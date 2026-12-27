# conditional-routing Specification

## Purpose
Decides which destination a click on a link with conditions goes to, so that each condition set in the dashboard does what it says there.

## Requirements

### Requirement: Matching a condition
A condition SHALL match a click when all of its rules match. A condition stored with an explicit "or" operator SHALL match when any of its rules matches. A condition without rules SHALL never match. Conditions SHALL be checked in order, the first match SHALL decide the destination, and a click that matches none SHALL go to the link's own destination.

#### Scenario: Only some rules match
- **WHEN** a condition asks for country Germany and system iOS, and an Android visitor from Germany clicks
- **THEN** the condition does not match

#### Scenario: Empty condition
- **WHEN** a link has a stored condition without rules
- **THEN** no visitor is sent to that condition's destination

### Requirement: Comparisons
"Greater than" SHALL match values above the given one and "less than" values below it, not the value itself, for day of week, day of month, month and the random share. "After" and "before" SHALL do the same for dates. Days, months and dates SHALL be those of the click in UTC.

#### Scenario: Random share
- **WHEN** a condition's only rule is random less than 20
- **THEN** about 20 percent of the visitors are sent to its destination

#### Scenario: Before a date
- **WHEN** a rule says before 2026-12-31
- **THEN** it matches on 2026-12-30 and not on 2026-12-31

#### Scenario: Month
- **WHEN** a rule says month equals December
- **THEN** it matches every day of December and no other day

### Requirement: Values the dashboard offers
Every value the dashboard offers for a rule SHALL be able to match. A browser compared with "equals" or "is one of" SHALL match on phones, tablets and computers. Device types SHALL be told apart the same way as in the link statistics.

#### Scenario: Chrome on a phone
- **WHEN** a rule says the browser equals Chrome and a visitor uses Chrome on Android
- **THEN** the rule matches

#### Scenario: Device type
- **WHEN** a rule says the device equals Mobile
- **THEN** it matches an iPhone, and neither an iPad nor a Mac

#### Scenario: macOS
- **WHEN** a rule says the system equals macOS and a visitor uses a Mac
- **THEN** the rule matches

### Requirement: Invalid conditions
The API SHALL refuse a link whose condition it cannot read, and SHALL NOT store it in part. The dashboard SHALL ask for at least one rule in every condition before saving. A malformed request header SHALL make the rule that reads it not match, and SHALL NOT stop the redirect.

#### Scenario: Unknown comparison
- **WHEN** a link is created or updated with a condition that uses an unknown comparison
- **THEN** the request fails with a client error and nothing is saved

#### Scenario: Malformed language header
- **WHEN** a visitor's browser sends a one-letter language to a link with a language rule
- **THEN** the visitor is redirected to the link's own destination
