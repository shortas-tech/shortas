# Spec Delta

## ADDED Requirements

### Requirement: Every page fits narrow viewports
Every dashboard page and dialog SHALL render at viewport widths down to 360px without horizontal page scrolling and without content cut off at the right edge. Only code blocks may scroll sideways, inside their own block.

#### Scenario: QR designer
- **WHEN** a member opens a route's QR designer on a 360px-wide viewport
- **THEN** the preview and every setting are fully visible

#### Scenario: Conversion event log
- **WHEN** a member opens a conversion's event log on a 360px-wide viewport
- **THEN** each event's step, status, reason and value are visible without scrolling sideways

### Requirement: Tables stack on narrow viewports
At viewport widths too narrow for its columns, a dashboard table SHALL show each row as stacked lines, with the row's name first and its main figure or status visible, and each other value labelled where its meaning is not clear.

#### Scenario: Plan table
- **WHEN** a user opens Settings on a 360px-wide viewport
- **THEN** each feature's description uses the full width, with its included and in-use values labelled

### Requirement: Names stay readable on narrow viewports
Row actions SHALL NOT squeeze a row's name. A domain, route or conversion name SHALL be shown on one line, cut short with an ellipsis when it does not fit, with the full value available.

#### Scenario: Domain name on a phone
- **WHEN** a member opens Domains on a 360px-wide viewport with the domain `links.northwind.example`
- **THEN** its name is shown on one line in full
