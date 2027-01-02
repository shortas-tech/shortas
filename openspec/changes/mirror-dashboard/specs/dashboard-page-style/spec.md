# Spec Delta

## MODIFIED Requirements

### Requirement: Ruled sections instead of cards
Dashboard pages SHALL open each section with a heavy rule above its heading, on the page's own background, and SHALL end it with space rather than a rule. Light rules SHALL divide the rows of tables and of lists with details or actions. They SHALL NOT put sections in bordered or shadowed cards. Dialogs, menus and other surfaces that float over the page are exempt.

#### Scenario: Any page in the app shell
- **WHEN** a member opens any page from the top bar or its menus
- **THEN** each section starts with a rule and a heading, and no section is drawn as a card

#### Scenario: Dialog
- **WHEN** a member opens the Add Domain dialog
- **THEN** it is shown as a surface with its own background and edge over the page

### Requirement: One line per boundary
Dashboard pages SHALL draw at most one line between two neighbouring parts of a page. The last row of a list or table SHALL have no line below it. A section heading SHALL have no line below it when visible column names follow, because those have their own. Lines in a grid of figures SHALL run only between figures.

#### Scenario: Two sections in a row
- **WHEN** a member views Top Destinations followed by Devices on the Dashboard
- **THEN** the only line between the last destination and the Devices heading is the heavy line that opens Devices

#### Scenario: Table under a heading
- **WHEN** a member views Top Destinations on a 1440px-wide viewport
- **THEN** there is no line between the heading and the column names, and one line below the column names

#### Scenario: Table stacked on a phone
- **WHEN** the same section is shown on a 360px-wide viewport, where the column names are hidden
- **THEN** there is one line between the heading or its sort control and the first destination

#### Scenario: Figures in two columns
- **WHEN** a member views the key figures on a 360px-wide viewport
- **THEN** lines are shown only between the figures, and none stops short or doubles another

### Requirement: The same spacing on every page
The gap between sections, the gap between a page's header or toolbar and its first section, and the height of single-line rows of the same kind SHALL be the same on every dashboard page at the same viewport width.

#### Scenario: Gap between sections
- **WHEN** a member moves between the Dashboard, a route's analytics, a conversion's analytics and Settings
- **THEN** the space between one section's content and the next section's line is the same on all four

#### Scenario: Table rows
- **WHEN** a member compares the Dashboard's Top Destinations with a route's Top Destinations on a 1440px-wide viewport
- **THEN** their rows have the same height

### Requirement: Green and red carry a meaning
Dashboard pages SHALL use green and red only for a change against an earlier period, a status, an error or a destructive action, and SHALL always pair them with a word or sign. In addition, bars and chart lines of net revenue SHALL be green where clicks are shown beside or above them in blue, and SHALL be named in words with their amounts available as text. A figure SHALL NOT be green or red merely because of what it measures.

#### Scenario: Net revenue
- **WHEN** the Dashboard shows net revenue
- **THEN** the amount uses the normal text colour

#### Scenario: Revenue beside clicks
- **WHEN** a member looks at a route's row in the link ranking
- **THEN** its clicks bar is blue, its net revenue bar is green, and both have their amount beside them

#### Scenario: Falling clicks
- **WHEN** clicks fell by 12% against the preceding period
- **THEN** the change is red and shows a downward sign with "12%"
