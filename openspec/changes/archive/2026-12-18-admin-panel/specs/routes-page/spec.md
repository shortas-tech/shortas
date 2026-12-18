# Spec Delta

## MODIFIED Requirements

### Requirement: Route actions menu
Each route card SHALL have an actions menu button, always visible, that opens the actions allowed for that route: Copy URL and QR Code always; Edit and Delete unless the workspace is read-only; and, for the Owner, Swap for a route suspended by the plan. The menu SHALL NOT offer Unblock; a blocked route's card SHALL instead say that only an administrator can lift the block. Opening the menu SHALL NOT open the route.

#### Scenario: Actions on an active route
- **GIVEN** a workspace that is not read-only and an active route
- **WHEN** the user opens that card's actions menu
- **THEN** it offers Copy URL, QR Code, Edit and Delete, and the URL stays `/routes`

#### Scenario: Read-only workspace
- **GIVEN** a workspace suspended by the Owner's plan
- **WHEN** the user opens a card's actions menu
- **THEN** it offers Copy URL and QR Code only

#### Scenario: Actions on a blocked route
- **GIVEN** a workspace that is not read-only and a route blocked by a safety check
- **WHEN** the Owner opens that card's actions menu
- **THEN** it offers Copy URL, QR Code, Edit and Delete and no Unblock, and the card says only an administrator can lift the block
