# Spec Delta

## ADDED Requirements

### Requirement: Hero example compares clicks with revenue
The hero's example SHALL list several links with the clicks and the revenue of each, and SHALL show both as proportions that can be compared across links at a glance. The most clicked link in the example SHALL NOT be the one that earned the most.

#### Scenario: Comparing links
- **WHEN** a visitor looks at the hero's example
- **THEN** they can see for each link how its clicks and its revenue compare with the other links, without choosing anything

#### Scenario: Changing the order
- **WHEN** a visitor sorts the example by clicks
- **THEN** the most clicked link moves to the top, and its revenue is still visible

### Requirement: Each feature is presented once
The features section SHALL present each feature in one place, with its name and what the customer can do with it. On wide screens every description SHALL be visible without interaction. On phone-width screens descriptions SHALL open and close under their feature's name, with the first one open.

#### Scenario: Wide screen
- **WHEN** a visitor reaches the features section on a wide screen
- **THEN** they can read every feature's description without clicking, and no feature appears twice

#### Scenario: Phone
- **WHEN** a visitor on a phone-width screen chooses a closed feature
- **THEN** its description opens directly under its name

#### Scenario: Screen reader on a phone
- **WHEN** a screen reader reaches a feature's name on a phone-width screen
- **THEN** it announces whether the description is open or closed

### Requirement: Readable text
Text on the landing page SHALL have a contrast ratio of at least 4.5:1 against its background, or 3:1 for large text, in light and dark sections alike.

#### Scenario: Small revenue figures
- **WHEN** a visitor reads a small revenue figure or change in an example
- **THEN** its contrast with the background behind it is at least 4.5:1

#### Scenario: Selected row
- **WHEN** a row in an example is highlighted
- **THEN** its secondary text still has a contrast of at least 4.5:1

### Requirement: Keyboard use
Every control on the landing page SHALL be reachable and usable with the keyboard alone, and SHALL show visibly when it has the focus.

#### Scenario: Moving through the page
- **WHEN** a visitor presses Tab from the top of the page to the bottom
- **THEN** every link and control gets a visible focus, and none that is hidden gets it

#### Scenario: Using an example
- **WHEN** a visitor focuses a control in an example and presses Enter
- **THEN** it does the same as a click

### Requirement: Only the hosted service is offered
The landing page SHALL NOT promote an open-source edition or self-hosting, and SHALL NOT link to a source code repository.

#### Scenario: Looking for source code
- **WHEN** a visitor looks through the header, the mobile menu, every section and the footer
- **THEN** they find no link to GitHub and no mention of an open-source edition or self-hosting

### Requirement: Outbound links open for everyone
Every external link on the landing page SHALL lead to a page that the public can open.

#### Scenario: Documentation link
- **WHEN** a visitor who is not signed in anywhere opens a documentation link
- **THEN** the documentation page loads

## MODIFIED Requirements

### Requirement: Works on small screens
The landing page SHALL fit a 360px wide screen without horizontal page scrolling. No text or control SHALL be cut off at the edge of its container, and example addresses SHALL NOT break in the middle of a word.

#### Scenario: Phone
- **WHEN** a visitor opens the page on a 360px wide screen
- **THEN** every section is readable without scrolling sideways

#### Scenario: Agencies example on a phone
- **WHEN** a visitor looks at the agencies example on a 360px wide screen
- **THEN** every member's address and role is fully visible

#### Scenario: Example address on a phone
- **WHEN** an example link's address does not fit on one line on a 360px wide screen
- **THEN** it wraps before a slash or a dot, or is shortened, not split inside a word

### Requirement: Sections in buying order
The landing page SHALL present its sections in this order: hero, conversion tracking, agencies, features, AI assistants, how it works, pricing, FAQ, closing call to action, footer.

#### Scenario: Reading down the page
- **WHEN** a visitor scrolls from top to bottom
- **THEN** they meet the sections in that order

### Requirement: FAQ
The landing page SHALL have an FAQ reachable at `#faq`. It SHALL answer what happens when a subscription is cancelled, what happens above the monthly click limit and the other limits, whose plan applies in a shared workspace, and how payment works.

#### Scenario: Over the click limit
- **WHEN** a visitor reads what happens above the monthly click limit
- **THEN** they learn that links keep redirecting and clicks keep being recorded, and that analytics are paused until the next month or an upgrade

#### Scenario: Cancelling
- **WHEN** a visitor reads what happens when they cancel Pro
- **THEN** they learn that Pro lasts until the paid period ends, and that links, domains and workspaces above the Free limits are then suspended, not deleted

#### Scenario: Shared workspace
- **WHEN** a visitor reads whether invited people need to pay
- **THEN** they learn that the workspace owner's plan applies, except for AI assistants, which need Pro for each person who connects one

#### Scenario: Keyboard use
- **WHEN** a visitor moves through the FAQ with the keyboard only
- **THEN** they can reach, open and close every question

### Requirement: Footer
The footer SHALL group links to the product sections, contact and documentation. It SHALL show the configured sales address.

#### Scenario: Contact from the footer
- **WHEN** a visitor looks for a contact in the footer
- **THEN** they find the sales address as a link that opens an email

## REMOVED Requirements

### Requirement: Open-source edition
**Reason**: The page sells the hosted service. An offer to self-host leads buyers away from signing up.
**Migration**: The public repository and the self-hosting guide on the documentation site stay available. Old links to `#open-source` open the top of the page.

### Requirement: Working outbound links
**Reason**: Its only scenario was about the source code link, which is gone.
**Migration**: Replaced by "Outbound links open for everyone", with the same rule for the links that remain.
