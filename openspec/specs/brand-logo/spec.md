# brand-logo Specification

## Purpose

Defines how the landing page and the dashboard show the Shortas logo inside their pages, so the logo a visitor sees in the page matches the icon in their browser tab.

## Requirements

### Requirement: Landing header logo
The landing page header SHALL show the Shortas mark (the same mark as the browser icon) followed by the lowercase wordmark "shortas" ending in an amber dot. The logo SHALL link to the top of the page and SHALL be announced to assistive technology as "Shortas".

#### Scenario: Visitor sees the logo
- **WHEN** a visitor opens the landing page
- **THEN** the header's left end shows the mark and then "shortas." with an amber dot

#### Scenario: Screen reader
- **WHEN** a screen reader reaches the header logo
- **THEN** it announces a link named "Shortas", not the separate letters or the dot

#### Scenario: Phone width
- **WHEN** the landing page is shown on a 360px-wide viewport
- **THEN** the mark and wordmark stay on one line beside the menu button, without overlapping it

### Requirement: Landing footer logo
The landing page footer SHALL show the Shortas mark followed by the "shortas." wordmark with an amber dot, in place of the plain name "Shortas". The footer's brand heading SHALL still be announced to assistive technology as "Shortas".

#### Scenario: Visitor reaches the footer
- **WHEN** a visitor scrolls to the landing page footer
- **THEN** the brand column shows the mark and "shortas." above the tagline

#### Scenario: Screen reader
- **WHEN** a screen reader lists the footer's headings
- **THEN** the brand heading is announced as "Shortas", not as the separate letters or the dot

### Requirement: Dashboard logo
Everywhere the dashboard shows the Shortas logo (the sidebar, the logged-out page and the invitation page), it SHALL show the Shortas mark instead of the lightning bolt. The sidebar SHALL follow the mark with the same lowercase "shortas" wordmark ending in an amber dot as the landing page, and its logo link SHALL be announced to assistive technology as "Shortas".

#### Scenario: Sidebar
- **WHEN** a signed-in user looks at the sidebar header
- **THEN** it shows the Shortas mark followed by "shortas." with an amber dot, in place of the uppercase "SHORTAS"

#### Scenario: Sidebar logo for screen readers
- **WHEN** a screen reader reaches the sidebar logo
- **THEN** it announces a link named "Shortas"

#### Scenario: Logged-out and invitation pages
- **WHEN** a user opens the logged-out page or an invitation page
- **THEN** the logo above the heading is the Shortas mark

### Requirement: Logo stays visible on dark backgrounds
The in-page mark SHALL keep a visible tile edge on dark backgrounds, including the landing page and the dashboard's dark theme, so the tile does not merge into a navy or near-black surface.

#### Scenario: Dashboard dark theme
- **GIVEN** the dashboard is in its dark theme
- **WHEN** the user looks at the sidebar logo
- **THEN** the tile's outline is distinguishable from the sidebar background, and the "s" and dot are visible

#### Scenario: Dashboard light theme
- **GIVEN** the dashboard is in its light theme
- **WHEN** the user looks at the sidebar logo
- **THEN** the mark appears as a navy tile with no visible light outline
