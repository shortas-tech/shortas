# dashboard-page-layout Specification

## Purpose

Defines where a dashboard page's content column sits within the app shell and how wide it is, so moving between pages never shifts where the content starts.

## Requirements

### Requirement: Page content starts next to the sidebar
Every dashboard page's content column, including its page header, SHALL start at the same horizontal position, a fixed padding to the right of the sidebar, at every viewport width. Content SHALL NOT be centered in the content area: on wide viewports the spare space stays to the right of the content.

#### Scenario: Wide viewport
- **WHEN** a user on a 1920px-wide viewport opens the Domains page
- **THEN** the page title starts one content padding to the right of the sidebar, with no extra gap

#### Scenario: Switching from Domains to AI assistants
- **WHEN** a user on a 1920px-wide viewport moves from the Domains page to the AI assistants page
- **THEN** the AI assistants page title starts at the same horizontal position as the Domains page title

#### Scenario: Switching from Workspaces to Settings
- **WHEN** a user on a 1440px-wide viewport moves from the Workspaces page to the Settings page
- **THEN** the Settings page title starts at the same horizontal position as the Workspaces page title

### Requirement: Narrow-content pages share one width
The AI assistants and Settings pages SHALL limit their content column to the same maximum width of 820px, aligned to the shared left edge, and SHALL NOT center that column in the remaining space.

#### Scenario: Wide viewport
- **WHEN** the Settings page is shown on a viewport wide enough for a content column over 820px
- **THEN** its sections are 820px wide, match the AI assistants page's content width, and leave the extra space to their right

#### Scenario: Narrow viewport
- **WHEN** either page is shown on a viewport whose content area is narrower than 820px
- **THEN** the content column fills the available width with the same side padding as other pages, without horizontal scrolling

### Requirement: Settings page has a page header
The Settings page SHALL open with a page header like other dashboard pages: the title "Settings" and a one-line subtitle describing what the page manages.

#### Scenario: Opening Settings
- **WHEN** a user opens the Settings page
- **THEN** a "Settings" page title and subtitle appear above the plan card, styled like the AI assistants page header

### Requirement: Settings security link opens the right account page
The Settings page's Security card SHALL link to the account console page where the user changes their password and sets up two-factor authentication, using the account console's current URL scheme. It SHALL NOT offer links to account console pages that have nothing to manage, such as linked social accounts when no identity provider is configured.

#### Scenario: Change Password
- **WHEN** a user clicks Change Password on the Settings page
- **THEN** the account console opens in a new tab on its "Signing in" page, showing the password and two-factor authentication sections

#### Scenario: No identity providers
- **WHEN** the realm has no identity providers configured
- **THEN** the Security card shows no Social Logins link

### Requirement: Footer links
The dashboard footer SHALL link to the published Terms and privacy policy. It SHALL NOT link to GitHub. In an environment without a landing site, it SHALL leave out the two links instead of showing links that lead nowhere.

#### Scenario: Footer
- **WHEN** a member scrolls to the end of any dashboard page
- **THEN** the footer shows the copyright line, Terms and Privacy, and no GitHub link

#### Scenario: Open the Terms
- **WHEN** a member clicks Terms in the footer
- **THEN** the Terms open in a new tab

#### Scenario: No landing site
- **GIVEN** an environment with no landing address configured
- **WHEN** a member looks at the footer
- **THEN** it shows only the copyright line

### Requirement: Forms use the narrow width
The route form and the conversion form SHALL limit their content column to 820px, aligned to the shared left edge.

#### Scenario: Create a route on a wide viewport
- **WHEN** a member opens `/routes/new` on a 1440px-wide viewport
- **THEN** the form is 820px wide and the spare space is to its right
