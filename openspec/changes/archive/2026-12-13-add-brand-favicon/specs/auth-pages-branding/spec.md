# Spec Delta

## ADDED Requirements

### Requirement: Keycloak pages use the Shortas mark
Every Shortas-branded Keycloak page (the sign-in pages, the account console and the admin console) SHALL show the Shortas mark, the same mark as the landing page and dashboard, wherever it shows a Shortas logo, and SHALL declare the Shortas mark as its browser tab icon. No Keycloak page SHALL show the former lightning-bolt logo.

#### Scenario: Sign-in page on a wide screen
- **WHEN** a user opens the Shortas sign-in page on a viewport wide enough to show the branding panel
- **THEN** the branding panel shows the Shortas mark above the product name, with the tile's edge visible against the dark panel

#### Scenario: Sign-in page on a phone
- **WHEN** a user opens the Shortas sign-in page on a phone-width viewport, where the branding panel is hidden
- **THEN** the form card shows the Shortas mark above the page heading

#### Scenario: Console mastheads
- **WHEN** a user opens the account console, or an operator opens the admin console
- **THEN** the masthead logo is the Shortas mark followed by the lowercase "shortas" wordmark ending in an amber dot, as on the landing page and dashboard

#### Scenario: Tab icon
- **WHEN** a user has a sign-in page, the account console or the admin console open in a browser tab
- **THEN** the tab shows the same Shortas icon as the landing page and dashboard tabs
