# Spec Delta

## MODIFIED Requirements

### Requirement: Navigation reachable on narrow viewports
At viewport widths of 900px and below, the system SHALL show a menu button in the topbar that opens the main navigation as an off-canvas drawer, so navigation is reachable without hover.

#### Scenario: Open navigation on a phone
- **GIVEN** a viewport 375px wide on a touch device
- **WHEN** the user taps the menu button in the topbar
- **THEN** a drawer slides in containing Dashboard, Routes, Domains, Workspaces, Clickstream, Conversions, AI assistants, API keys, Settings, and the theme toggle

#### Scenario: Navigation hidden by default
- **GIVEN** a viewport 900px wide or narrower
- **WHEN** any page loads
- **THEN** the navigation drawer is closed and page content uses the full viewport width

#### Scenario: Desktop unchanged
- **GIVEN** a viewport wider than 900px
- **WHEN** any page loads
- **THEN** the main pages are links in the top bar and no menu button is shown

### Requirement: Compact topbar on narrow viewports
At viewport widths of 900px and below, the topbar SHALL fit within the viewport width without overflow, with the user menu button showing only its icon.

#### Scenario: Topbar on a phone
- **GIVEN** a viewport 375px wide and a signed-in user with a long email address
- **WHEN** any page loads
- **THEN** the menu button, workspace switcher, notifications, and user menu button are all visible within the viewport and the email is not shown in the button

#### Scenario: User menu still accessible
- **GIVEN** a viewport 375px wide
- **WHEN** the user taps the user menu button
- **THEN** the user menu opens showing username, email, AI assistants, API keys, Settings, the theme, and Logout, fully within the viewport
