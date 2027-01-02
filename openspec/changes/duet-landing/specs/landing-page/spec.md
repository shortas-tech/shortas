# landing-page Specification Delta

## ADDED Requirements

### Requirement: Colours of the hero example are named
The hero's example SHALL have a legend that names the colour of clicks and the colour of revenue. The legend SHALL be visible on wide and phone-width screens.

#### Scenario: First look at the example
- **WHEN** a visitor looks at the bars in the hero's example
- **THEN** a legend in the same frame says which colour is clicks and which is revenue

#### Scenario: Legend on a phone
- **WHEN** a visitor looks at the hero's example on a 360px wide screen
- **THEN** the legend is visible and nothing in the example is cut off

### Requirement: Accents are decoration
Petrol and lime accents on the landing page SHALL NOT be the only sign of anything a visitor needs to know. Decorative marks and lines SHALL be hidden from screen readers.

#### Scenario: Paid feature
- **WHEN** a visitor who cannot tell colours apart reaches a section about a paid feature
- **THEN** its label says in words which plans include it

#### Scenario: Screen reader in the hero
- **WHEN** a screen reader reads the hero
- **THEN** it announces the audience, the heading and the example without the decorative marks

### Requirement: Closing section stands out
The closing section SHALL differ from the sections around it by a dark background, and its "Start free" button SHALL be the most prominent thing in it.

#### Scenario: End of the page
- **WHEN** a visitor reaches the closing section
- **THEN** "Start free" stands out from "Contact sales" beside it

#### Scenario: Keyboard focus on the dark background
- **WHEN** a visitor moves to a button of the closing section with the keyboard
- **THEN** the focus indicator has a contrast of at least 3:1 against the dark background
