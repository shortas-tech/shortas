# Spec Delta

## ADDED Requirements

### Requirement: One line per boundary
Dashboard pages SHALL draw at most one line between two neighbouring parts of a page. The last row of a list or table SHALL have no line below it. A section heading SHALL have no line below it when visible column names follow, because those have their own. Lines in a grid of figures SHALL run only between figures.

#### Scenario: Two sections in a row
- **WHEN** a member views Top Performing Routes followed by Traffic Sources on the Dashboard
- **THEN** the only line between the last route and the Traffic Sources heading is the heavy line that opens Traffic Sources

#### Scenario: Table under a heading
- **WHEN** a member views Top Performing Routes on a 1440px-wide viewport
- **THEN** there is no line between the heading and the column names, and one line below the column names

#### Scenario: Table stacked on a phone
- **WHEN** the same section is shown on a 360px-wide viewport, where the column names are hidden
- **THEN** there is one line between the heading or its sort control and the first route

#### Scenario: Figures in two columns
- **WHEN** a member views the key figures on a 360px-wide viewport
- **THEN** lines are shown only between the figures, and none stops short or doubles another

### Requirement: Bar lists have no lines between rows
Lists that show each row's share as a bar SHALL separate their rows with even space and SHALL NOT draw lines between them.

#### Scenario: Traffic sources
- **WHEN** a member views Traffic Sources beside Top Countries
- **THEN** no lines are drawn between the rows of either list, and the rows of both have the same height

### Requirement: Closed form sections are lighter than open ones
In a form with sections that open and close, closed sections SHALL be divided by light lines. An open section SHALL start with the same heavy line as any other section.

#### Scenario: Create a route
- **WHEN** a member opens the create route form with Redirect Options, Conditional Routes and Tags & Options closed
- **THEN** light lines divide the three, and the only heavy line is above Link Setup

#### Scenario: Open a section
- **WHEN** the member opens Conditional Routes
- **THEN** a heavy line is shown above its heading

### Requirement: The same spacing on every page
The gap between sections, the gap between a page's header or toolbar and its first section, and the height of single-line rows of the same kind SHALL be the same on every dashboard page at the same viewport width.

#### Scenario: Gap between sections
- **WHEN** a member moves between the Dashboard, a route's analytics, a conversion's analytics and Settings
- **THEN** the space between one section's content and the next section's line is the same on all four

#### Scenario: Table rows
- **WHEN** a member compares Top Performing Routes with Top Destinations on a 1440px-wide viewport
- **THEN** their rows have the same height

## MODIFIED Requirements

### Requirement: Ruled sections instead of cards
Dashboard pages SHALL open each section with a heavy rule above its heading, on the page's own background, and SHALL end it with space rather than a rule. Light rules SHALL divide the rows of tables and of lists with details or actions. They SHALL NOT put sections in bordered or shadowed cards. Dialogs, menus and other surfaces that float over the page are exempt.

#### Scenario: Any page in the app shell
- **WHEN** a member opens any page from the sidebar
- **THEN** each section starts with a rule and a heading, and no section is drawn as a card

#### Scenario: Dialog
- **WHEN** a member opens the Add Domain dialog
- **THEN** it is shown as a surface with its own background and edge over the page
