# landing-pricing Specification

## Purpose

Defines how the public landing page presents the hosted Shortas options (Free, Pro and a dedicated managed instance), with their limits, prices and calls to action.

## Requirements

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

### Requirement: Hosted plan limits match the seeded plans
The Free, Pro and Agency options SHALL show the limits of the plans the hosted service seeds: links (routes), monthly clicks, custom domains, workspaces and workspace members, plus whether conversions, the MCP server and API access are included. Free SHALL show a price of 0 EUR, Pro SHALL show 9 EUR per month and Agency SHALL show 49 EUR per month.

#### Scenario: Free limits
- **WHEN** a visitor reads the Free option
- **THEN** it shows 0 EUR, 50 links, 10,000 clicks per month, 1 custom domain, 1 workspace and 2 workspace members, without conversions, the MCP server or API access

#### Scenario: Pro limits
- **WHEN** a visitor reads the Pro option
- **THEN** it shows 9 EUR per month, 1,000 links, 100,000 clicks per month, 3 custom domains, 3 workspaces and 10 workspace members, with conversions, the MCP server and API access included

#### Scenario: Agency limits
- **WHEN** a visitor reads the Agency option
- **THEN** it shows 49 EUR per month, 10,000 links, 1,000,000 clicks per month, 50 custom domains, 50 workspaces and 50 workspace members, with conversions, the MCP server and API access included

### Requirement: Free and Pro lead to the dashboard
The calls to action of the Free and Pro options SHALL link to the configured dashboard URL. Pro's call to action SHALL say "Get Pro" and SHALL link to the dashboard with an upgrade intent for Pro, so that the visitor is taken to checkout after signing in. The landing page SHALL NOT take payment details itself.

#### Scenario: Free call to action
- **WHEN** a visitor clicks Free's call to action
- **THEN** they go to the dashboard URL

#### Scenario: Pro call to action
- **WHEN** a visitor clicks Pro's "Get Pro" call to action
- **THEN** they go to the dashboard URL with an upgrade intent for Pro

#### Scenario: No payment form on the landing page
- **WHEN** a visitor reads the pricing section
- **THEN** no field for card or payment details is shown on the landing page

### Requirement: Dedicated instance by contacting sales
The Dedicated option SHALL describe a single-tenant managed instance with custom pricing. It SHALL NOT claim any feature the product does not have. Its call to action SHALL be "Contact sales" and SHALL open an email to the configured sales address.

#### Scenario: Contact sales
- **WHEN** a visitor clicks "Contact sales"
- **THEN** their email client opens a new message to the sales address

#### Scenario: Address visible
- **WHEN** a visitor reads the Dedicated option
- **THEN** the sales address is shown as text they can copy

#### Scenario: Custom pricing
- **WHEN** a visitor reads the Dedicated option
- **THEN** it shows custom pricing instead of a number

### Requirement: Configurable sales address
The sales address SHALL be configurable at deploy time, in the same way as the dashboard URL, and SHALL default to `sales@shortas.com` when no value is set.

#### Scenario: Default address
- **WHEN** the landing page is deployed without a sales address
- **THEN** "Contact sales" opens an email to `sales@shortas.com`

#### Scenario: Configured address
- **WHEN** the landing page is deployed with the sales address set to `hello@example.com`
- **THEN** "Contact sales" opens an email to `hello@example.com`

### Requirement: Pricing in the navigation
The header navigation SHALL include a "Pricing" link to `#pricing`, on desktop and in the mobile menu. On mobile, the link SHALL close the menu when clicked, like the other section links.

#### Scenario: Navigate to pricing
- **WHEN** a visitor clicks "Pricing" in the header
- **THEN** the page scrolls to the pricing section

#### Scenario: Mobile menu closes
- **WHEN** a visitor opens the mobile menu and clicks "Pricing"
- **THEN** the menu closes and the page scrolls to the pricing section

### Requirement: Responsive layout
The pricing options SHALL be joined columns of one table on wide screens, with their buttons on one line. On medium screens they SHALL stand two by two, and on narrow screens they SHALL be stacked.

#### Scenario: Wide screen
- **WHEN** a visitor views the pricing section on a 1440px wide screen
- **THEN** the four options stand side by side in one frame, and their buttons are at the same height

#### Scenario: Narrow screen
- **WHEN** a visitor views the pricing section on a phone-width screen
- **THEN** the four options are stacked vertically with no horizontal scrolling

### Requirement: Agency leads to checkout
Agency's call to action SHALL say "Get Agency" and SHALL link to the dashboard with an upgrade intent for Agency, so that the visitor is taken to checkout after signing in.

#### Scenario: Agency call to action
- **WHEN** a visitor clicks "Get Agency"
- **THEN** they go to the dashboard URL with an upgrade intent for Agency
