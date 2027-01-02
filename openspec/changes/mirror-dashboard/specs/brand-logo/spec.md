# Spec Delta

## MODIFIED Requirements

### Requirement: Dashboard logo
Everywhere the dashboard shows the Shortas logo (the top bar, the logged-out page and the invitation page), it SHALL show the Shortas mark instead of the lightning bolt. The top bar SHALL follow the mark with the same lowercase "shortas" wordmark ending in an amber dot as the landing page, and its logo link SHALL be announced to assistive technology as "Shortas".

#### Scenario: Sidebar
- **WHEN** a signed-in user looks at the top bar
- **THEN** it shows the Shortas mark followed by "shortas." with an amber dot, in place of the uppercase "SHORTAS"

#### Scenario: Sidebar logo for screen readers
- **WHEN** a screen reader reaches the logo in the top bar
- **THEN** it announces a link named "Shortas"

#### Scenario: Logged-out and invitation pages
- **WHEN** a user opens the logged-out page or an invitation page
- **THEN** the logo above the heading is the Shortas mark

### Requirement: Logo stays visible on dark backgrounds
The in-page mark SHALL keep a visible tile edge on dark backgrounds, including the landing page and the dashboard's dark theme, so the tile does not merge into a navy or near-black surface.

#### Scenario: Dashboard dark theme
- **GIVEN** the dashboard is in its dark theme
- **WHEN** the user looks at the logo in the top bar
- **THEN** the tile's outline is distinguishable from the top bar background, and the "s" and dot are visible

#### Scenario: Dashboard light theme
- **GIVEN** the dashboard is in its light theme
- **WHEN** the user looks at the logo in the top bar
- **THEN** the mark appears as a navy tile with no visible light outline
