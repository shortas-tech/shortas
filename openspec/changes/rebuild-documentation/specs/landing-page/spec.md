# Spec Delta

## ADDED Requirements

### Requirement: Documentation links lead to the customer guide
Every documentation link on the landing page SHALL lead to the customer guide of the same environment. An environment that has no guide configured SHALL show no documentation links.

#### Scenario: Guide of the same environment
- **WHEN** a visitor of the `dev` landing page chooses "Docs"
- **THEN** the guide at `dev`'s own `docs` address opens

#### Scenario: No guide configured
- **WHEN** the landing page runs without a configured guide address
- **THEN** the header, the sections and the footer show no documentation link

## MODIFIED Requirements

### Requirement: AI assistants section
The landing page SHALL have an AI assistants section reachable at `#ai`. It SHALL name supported assistants, link to the dashboard's AI assistants page, and be marked as included in Pro. It SHALL link to the setup guide once the guide has that page.

#### Scenario: Connect an assistant
- **WHEN** a visitor chooses to connect an assistant
- **THEN** they go to the dashboard's AI assistants page

#### Scenario: Guide page not published
- **WHEN** the guide's AI assistants page is still a draft
- **THEN** the landing page shows no link to it

### Requirement: Footer
The footer SHALL group links to the product sections, contact and documentation. Its documentation links SHALL lead only to pages for customers. It SHALL show the configured sales address.

#### Scenario: Contact from the footer
- **WHEN** a visitor looks for a contact in the footer
- **THEN** they find the sales address as a link that opens an email

#### Scenario: Documentation in the footer
- **WHEN** a visitor looks at the documentation links in the footer
- **THEN** they find conversion tracking, the API and, once its page is published, AI assistants, and no link about the architecture
