# landing-pricing Specification Delta

## MODIFIED Requirements

### Requirement: Pricing section
The landing page SHALL have a pricing section reachable at the `#pricing` anchor. It SHALL show four hosted options in this order: Free, Pro, Agency and Dedicated. Each option SHALL show its name, its price and the main things it includes. Pro SHALL be marked as the most popular option, in words as well as by its look.

#### Scenario: Options shown in order
- **WHEN** a visitor scrolls to the pricing section
- **THEN** they see Free, Pro, Agency and Dedicated in that order, each with a name, a price and a list of what it includes

#### Scenario: Anchor link
- **WHEN** a visitor opens the landing page with `#pricing` in the URL
- **THEN** the page scrolls to the pricing section

#### Scenario: Pro highlighted
- **WHEN** a visitor views the pricing section
- **THEN** Pro is marked as the most popular option in words and no other option is

### Requirement: Responsive layout
The pricing options SHALL be joined columns of one table on wide screens, with their buttons on one line. On medium screens they SHALL stand two by two, and on narrow screens they SHALL be stacked.

#### Scenario: Wide screen
- **WHEN** a visitor views the pricing section on a 1440px wide screen
- **THEN** the four options stand side by side in one frame, and their buttons are at the same height

#### Scenario: Narrow screen
- **WHEN** a visitor views the pricing section on a phone-width screen
- **THEN** the four options are stacked vertically with no horizontal scrolling
