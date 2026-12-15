# Spec Delta

## MODIFIED Requirements

### Requirement: Sources on the Dashboard and route analytics
The Dashboard and route analytics SHALL show a Traffic Sources chart for the selected period. By default it SHALL list the five largest sources by clicks and Direct as its own entry, followed by Other with the clicks of every remaining source. A "Show all" control SHALL expand it to the ten largest sources, Direct and Other, and collapse it again. Clicks made before sources were recorded SHALL be stated in one line below the list, not as a bar.

#### Scenario: Many sources
- **WHEN** a workspace's clicks in the period come from 25 sources
- **THEN** the chart lists the five largest, Direct, then Other with the remaining clicks, and "Show all" lists the ten largest, Direct, then Other

#### Scenario: Few sources
- **WHEN** clicks in the period come from three sources
- **THEN** all three are listed, with no Other entry and no "Show all" control

#### Scenario: Clicks from before recording
- **WHEN** 40 clicks in the period were made before sources were recorded
- **THEN** a line below the list says 40 clicks have no recorded source
