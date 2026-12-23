# dashboard-page-style Specification

## Purpose
Defines how every dashboard page presents its content, so that pages read as one product, the most important information stands out, and nothing depends on colour or a mouse alone.

## Requirements

### Requirement: Ruled sections instead of cards
Dashboard pages SHALL separate their sections with a heavy rule above each section heading and light rules between rows, on the page's own background. They SHALL NOT put sections in bordered or shadowed cards. Dialogs, menus and other surfaces that float over the page are exempt.

#### Scenario: Any page in the app shell
- **WHEN** a member opens any page from the sidebar
- **THEN** each section starts with a rule and a heading, and no section is drawn as a card

#### Scenario: Dialog
- **WHEN** a member opens the Add Domain dialog
- **THEN** it is shown as a surface with its own background and edge over the page

### Requirement: Green and red carry a meaning
Dashboard pages SHALL use green and red only for a change against an earlier period, a status, an error or a destructive action, and SHALL always pair them with a word or sign. A figure SHALL NOT be green or red merely because of what it measures.

#### Scenario: Net revenue
- **WHEN** the Dashboard shows net revenue
- **THEN** the amount uses the normal text colour

#### Scenario: Falling clicks
- **WHEN** clicks fell by 12% against the preceding period
- **THEN** the change is red and shows a downward sign with "12%"

### Requirement: Readable contrast in both themes
Text on dashboard pages SHALL have a contrast of at least 4.5:1 against its background, or 3:1 for large text, in the light and the dark theme.

#### Scenario: Status labels
- **WHEN** a domain is shown as Pending in either theme
- **THEN** the word "Pending" has a contrast of at least 4.5:1

### Requirement: Pages work with the keyboard
Every control on a dashboard page SHALL be reachable and usable with the keyboard and SHALL show a visible focus indicator. A closed menu, drawer or dialog SHALL NOT receive focus.

#### Scenario: Actions menu
- **WHEN** a member focuses a row's actions button, presses Enter and then Escape
- **THEN** the menu opens, then closes, and focus returns to the button

### Requirement: Destructive actions are not the loudest
Delete and Archive SHALL NOT be drawn as a page's or row's primary action. Where a list row has several actions, its destructive action SHALL be the last item in the row's actions menu.

#### Scenario: Conversion list
- **WHEN** an Admin views the conversion list
- **THEN** each row shows Install and its Pause or Activate action, and Archive is in the row's actions menu

### Requirement: Pages outside the app shell share one layout
The setup, invitation, logged-out, suspended-account and sign-in error pages SHALL share one layout: the Shortas logo, a rule, and one narrow column on a plain background.

#### Scenario: Logged out
- **WHEN** a user logs out and then opens an invitation link
- **THEN** both pages show the logo, the rule and the column in the same places
