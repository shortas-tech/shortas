# web-fonts Specification

## Purpose
Keeps visitors' IP addresses from being sent to a font provider when they open a Shortas page, by serving fonts from Shortas itself.

## Requirements

### Requirement: Fonts come from Shortas
The landing page, the policy pages, the dashboard, the admin panel and the Shortas-branded Keycloak pages SHALL load web fonts only from their own address. They SHALL NOT contact Google's font servers.

#### Scenario: First visit to the landing page
- **WHEN** a visitor opens the landing page
- **THEN** the browser sends no request to `fonts.googleapis.com` or `fonts.gstatic.com`

#### Scenario: Keycloak sign-in page
- **WHEN** a user opens the Keycloak sign-in page
- **THEN** its fonts load from Keycloak's own address

### Requirement: Pages keep their look
Headings and large figures SHALL appear in Bricolage Grotesque, other text in DM Sans, and addresses and code in JetBrains Mono. Text SHALL stay readable while a font loads, and in scripts a typeface does not have.

#### Scenario: Slow connection
- **WHEN** a visitor opens a page and its font has not loaded yet
- **THEN** the text is shown in a system font

#### Scenario: Name in another script
- **WHEN** a user's name contains Cyrillic, Greek or Vietnamese letters
- **THEN** those letters appear in the same typeface as the rest, where the typeface has them, and in a system font otherwise
