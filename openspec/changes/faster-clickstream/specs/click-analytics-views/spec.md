# Spec Delta

## ADDED Requirements

### Requirement: Clickstream updates itself without piling up
While live, the Clickstream SHALL load new clicks 5 seconds after the previous answer arrived, and SHALL NOT ask again while an answer is outstanding. An answer for a period or workspace that is no longer selected SHALL NOT be shown.

#### Scenario: Slow answers
- **WHEN** each answer takes 8 seconds
- **THEN** there is never more than one automatic request at a time

#### Scenario: Period changed while loading
- **WHEN** a member switches from 30D to 1H and the answer for 30D arrives last
- **THEN** the page shows the clicks of 1H

### Requirement: Clickstream rests in a hidden tab
The Clickstream SHALL NOT load clicks while its browser tab is hidden. When the tab is shown again and the page is live, it SHALL load the newest clicks at once.

#### Scenario: Tab in the background
- **WHEN** a member leaves the live Clickstream in a hidden tab for 10 minutes
- **THEN** no clicks are requested in that time, and they are loaded as soon as the tab is shown

#### Scenario: Paused page
- **WHEN** a member pauses the Clickstream, hides the tab and shows it again
- **THEN** nothing is loaded until they resume or refresh

### Requirement: Clickstream keeps its clicks when an update fails
When an automatic update fails, the Clickstream SHALL keep showing the clicks and figures it has, and SHALL try again at the next update.

#### Scenario: One failed update
- **WHEN** the page shows 100 clicks and the next update fails
- **THEN** the 100 clicks stay on the page, and the following update replaces them
