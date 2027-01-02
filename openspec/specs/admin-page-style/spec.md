# admin-page-style Specification

## Purpose

Defines what every admin panel page has in common in how it looks and is operated, so that the panel reads as part of Shortas and is still never mistaken for the customer dashboard.

## Requirements

### Requirement: Ruled sections instead of cards
Admin pages SHALL open each section with a heavy rule on the page's own background and divide its rows with light rules. They SHALL NOT put sections in bordered or shadowed cards. Dialogs, menus and other surfaces that float over the page are exempt.

#### Scenario: Open a detail page
- **WHEN** an administrator opens a user's page
- **THEN** Plan, Owned workspaces, Access and History each start with a heavy rule and none sits in a card

### Requirement: One line per boundary
Admin pages SHALL draw at most one line between two neighbouring parts of a page. The last row of a list or table SHALL have no line below it. Lists that show each row's share as a bar SHALL have no lines between their rows.

#### Scenario: End of a list
- **WHEN** an administrator scrolls to the end of the users list
- **THEN** there is no line below the last user

#### Scenario: Routes by status
- **WHEN** an administrator looks at the routes by status on the overview
- **THEN** the statuses are separated by space, not by lines

### Requirement: The panel is recognisable as the admin panel
Every admin page SHALL show the Shortas mark, the lowercase "shortas" wordmark ending in an amber dot and an "Admin" label, and a dark bar across the top of the window, which the customer dashboard does not have. The logo link SHALL be announced to assistive technology as "Shortas Admin".

#### Scenario: Dashboard and panel side by side
- **WHEN** an administrator has the dashboard and the admin panel open
- **THEN** only the panel shows the "Admin" label and the dark bar

#### Scenario: On a phone
- **WHEN** an administrator opens the panel on a screen 360px wide
- **THEN** the logo, the "Admin" label and the dark bar are visible without opening the menu

### Requirement: Navigation on a phone
On a screen narrower than 768px the panel SHALL show one top bar with a button that opens the navigation as a drawer. Choosing a page, Escape and a tap beside the drawer SHALL close it. The closed drawer SHALL NOT receive focus, and closing it SHALL return focus to the button.

#### Scenario: Open a page on a phone
- **WHEN** an administrator opens the users list on a screen 360px wide
- **THEN** the page title is visible right below one top bar

#### Scenario: Close with the keyboard
- **GIVEN** the drawer is open
- **WHEN** the administrator presses Escape
- **THEN** the drawer closes and the menu button has the focus

### Requirement: Addresses stay readable
Short links, destinations, flagged addresses and host names SHALL NOT be broken inside a word, unless a single part is wider than its column.

#### Scenario: Long short link
- **WHEN** the short link `https://links.northwind.example/webinar` does not fit on one line
- **THEN** it wraps after a slash, a dot or a hyphen, not inside "webinar"

### Requirement: Colour carries a meaning
Admin pages SHALL use red only for a bad status, an error or a destructive action, and SHALL always pair it with a word. They SHALL use green only for revenue. A good status SHALL have the normal text colour. A count SHALL NOT be red merely because it is not zero.

#### Scenario: Blocked users
- **WHEN** the overview shows 2 blocked users
- **THEN** the number has the normal text colour

#### Scenario: Active route
- **WHEN** an administrator sees an active route in a list
- **THEN** the word "Active" has the normal text colour

### Requirement: Readable contrast
Text on admin pages SHALL have a contrast of at least 4.5:1 against its background, or 3:1 for large text.

#### Scenario: Quiet text
- **WHEN** a page shows secondary text such as a date or a hint, on any of its backgrounds
- **THEN** its contrast is at least 4.5:1

### Requirement: Pages work with the keyboard
Every control on an admin page SHALL be usable with the keyboard and SHALL show a visible focus indicator. An open dialog SHALL keep the focus inside it, and closing it SHALL return the focus to the control that opened it when that control still exists.

#### Scenario: Cancel a decision
- **GIVEN** an administrator opened the Allow confirmation from the review queue with the keyboard
- **WHEN** they press Escape
- **THEN** the dialog closes, nothing is changed and the focus is on the Allow button

### Requirement: Threats are named in words
Wherever the panel shows the threat type of a flagged address or route, it SHALL use the same words as the customer dashboard, such as "phishing" and "malware". A threat type without a known word SHALL be shown as it was reported.

#### Scenario: Flagged for phishing
- **GIVEN** a route blocked because of the threat type `SOCIAL_ENGINEERING`
- **WHEN** an administrator sees it in the review queue
- **THEN** its flagged address is marked "phishing"

#### Scenario: New threat type
- **WHEN** a flagged address has a threat type the panel does not know
- **THEN** the type is shown unchanged
