# Spec Delta

## MODIFIED Requirements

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
