# Spec Delta

## ADDED Requirements

### Requirement: Agency leads to checkout
Agency's call to action SHALL say "Get Agency" and SHALL link to the dashboard with an upgrade intent for Agency, so that the visitor is taken to checkout after signing in.

#### Scenario: Agency call to action
- **WHEN** a visitor clicks "Get Agency"
- **THEN** they go to the dashboard URL with an upgrade intent for Agency

## MODIFIED Requirements

### Requirement: Pricing section
The landing page SHALL have a pricing section reachable at the `#pricing` anchor. It SHALL show four hosted options in this order: Free, Pro, Agency and Dedicated. Each option SHALL show its name, its price and the main things it includes. Pro SHALL be marked as the most popular option.

#### Scenario: Options shown in order
- **WHEN** a visitor scrolls to the pricing section
- **THEN** they see Free, Pro, Agency and Dedicated in that order, each with a name, a price and a list of what it includes

#### Scenario: Anchor link
- **WHEN** a visitor opens the landing page with `#pricing` in the URL
- **THEN** the page scrolls to the pricing section

#### Scenario: Pro highlighted
- **WHEN** a visitor views the pricing section
- **THEN** Pro is marked as the most popular option and no other option is

### Requirement: Hosted plan limits match the seeded plans
The Free, Pro and Agency options SHALL show the limits of the plans the hosted service seeds: links (routes), monthly clicks, custom domains, workspaces and workspace members, plus whether conversions and the MCP server are included. Free SHALL show a price of 0 EUR, Pro SHALL show 9 EUR per month and Agency SHALL show 49 EUR per month.

#### Scenario: Free limits
- **WHEN** a visitor reads the Free option
- **THEN** it shows 0 EUR, 50 links, 10,000 clicks per month, 1 custom domain, 1 workspace and 2 workspace members, with neither conversions nor the MCP server

#### Scenario: Pro limits
- **WHEN** a visitor reads the Pro option
- **THEN** it shows 9 EUR per month, 1,000 links, 100,000 clicks per month, 3 custom domains, 3 workspaces and 10 workspace members, with conversions and the MCP server included

#### Scenario: Agency limits
- **WHEN** a visitor reads the Agency option
- **THEN** it shows 49 EUR per month, 10,000 links, 1,000,000 clicks per month, 50 custom domains, 50 workspaces and 50 workspace members, with conversions and the MCP server included

### Requirement: Responsive layout
The pricing options SHALL be shown side by side on wide screens and stacked on narrow screens.

#### Scenario: Narrow screen
- **WHEN** a visitor views the pricing section on a phone-width screen
- **THEN** the four options are stacked vertically with no horizontal scrolling
