# Spec Delta

## MODIFIED Requirements

### Requirement: Footer
The footer SHALL group links to the product sections, contact and documentation, and to the published policy pages. It SHALL show the configured sales address.

#### Scenario: Contact from the footer
- **WHEN** a visitor looks for a contact in the footer
- **THEN** they find the sales address as a link that opens an email

#### Scenario: Policies from the footer
- **GIVEN** the policy pages are published
- **WHEN** a visitor looks at the footer
- **THEN** they find links to Terms, Privacy, Cookies and Data processing agreement

## ADDED Requirements

### Requirement: Unknown addresses
The landing site SHALL answer an address that has no page with status 404 and a page that leads back to the home page.

#### Scenario: Mistyped address
- **WHEN** a visitor opens `/pricng`
- **THEN** they see that the page does not exist and a link to the home page, and the status is 404
