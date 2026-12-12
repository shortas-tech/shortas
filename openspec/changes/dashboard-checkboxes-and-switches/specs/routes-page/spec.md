# Spec Delta

## ADDED Requirements

### Requirement: Card selection hit area
On a device whose primary pointer is coarse, a route card's selection checkbox SHALL have a hit area at least 44px wide and 44px tall around it, in both the List and Grid layouts. A tap anywhere in that area SHALL tick or untick the checkbox, and SHALL NOT open the route.

#### Scenario: Near miss selects
- **GIVEN** a touch device showing the route cards
- **WHEN** the user taps inside the selection area of `alpha`'s card, just outside the visible box
- **THEN** `alpha` is selected and the URL stays `/routes`

#### Scenario: Untick from the hit area
- **GIVEN** a touch device and `alpha` is selected
- **WHEN** the user taps inside the selection area of `alpha`'s card
- **THEN** `alpha` is deselected and the URL stays `/routes`

#### Scenario: Grid layout
- **GIVEN** a touch device and the Grid layout
- **WHEN** the route cards are shown
- **THEN** each card's selection area is at least 44px wide and 44px tall, and does not cover the card's link or actions menu button

#### Scenario: Outside the area still opens
- **GIVEN** a touch device showing the route cards
- **WHEN** the user taps `alpha`'s card outside its selection area and actions menu
- **THEN** `alpha`'s analytics view opens
