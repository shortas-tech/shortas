# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Page content starts next to the sidebar`
- TO: `### Requirement: Page content lines up with the top bar`

## ADDED Requirements

### Requirement: Main pages in the top bar
Above 900px, the top bar SHALL show the logo, the workspace menu, links to Dashboard, Routes, Domains, Clickstream and Conversions, the notifications and the account menu, on one line. The current page SHALL be marked by more than colour and announced. The top bar SHALL stay in view while a page scrolls.

#### Scenario: Smallest width with the links
- **WHEN** a member opens any page on a 901px-wide viewport with a long workspace name
- **THEN** everything in the top bar fits on one line, and the workspace name is cut short first

#### Scenario: Current page
- **WHEN** a member views a route's analytics
- **THEN** Routes is marked as the current page

### Requirement: Other pages in the menus
The workspace menu SHALL list the member's workspaces and end with "Manage workspaces", which opens the Workspaces page. The account menu SHALL offer AI assistants, API keys, Settings, the keyboard shortcuts, the theme and Log out. Features the plan lacks SHALL carry their lock mark wherever they are listed. The shortcuts that open pages SHALL stay the same.

#### Scenario: API keys
- **WHEN** a member opens the account menu and chooses API keys
- **THEN** the API keys page opens

#### Scenario: Free plan
- **WHEN** a member of a workspace on the Free plan looks at the top bar and the account menu
- **THEN** Conversions, AI assistants and API keys each carry a lock mark with an accessible name

#### Scenario: Keyboard
- **WHEN** a member opens the account menu with Enter, moves through it with the arrow keys and presses Escape
- **THEN** each item can be reached, the menu closes, and the focus returns to its button

### Requirement: New route from any page
The top bar SHALL offer New route on every page except the Routes list, whose own header has it. It SHALL follow the same rules there as on the Routes page when the plan allows no more routes or the workspace is read-only.

#### Scenario: From the Dashboard
- **WHEN** a member chooses New route on the Dashboard
- **THEN** `/routes/new` opens

#### Scenario: Read-only workspace
- **WHEN** the workspace is read-only
- **THEN** the top bar does not offer New route

## MODIFIED Requirements

### Requirement: Page content lines up with the top bar
Every dashboard page's content column, including its page header, SHALL start at the same horizontal position as the logo in the top bar, at every viewport width above 900px. The top bar's content and the pages SHALL share one column of at most 1440px, centred in the window. A narrower page SHALL keep the column's left edge, with the spare space to its right.

#### Scenario: Wide viewport
- **WHEN** a user on a 1920px-wide viewport opens the Domains page
- **THEN** the page title starts directly below the left edge of the logo

#### Scenario: Switching from Domains to AI assistants
- **WHEN** a user on a 1920px-wide viewport moves from the Domains page to the AI assistants page
- **THEN** the AI assistants page title starts at the same horizontal position as the Domains page title

#### Scenario: Switching from Workspaces to Settings
- **WHEN** a user on a 1440px-wide viewport moves from the Workspaces page to the Settings page
- **THEN** the Settings page title starts at the same horizontal position as the Workspaces page title
