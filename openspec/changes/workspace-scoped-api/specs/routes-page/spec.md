# routes-page Specification

## MODIFIED Requirements

### Requirement: Route actions menu
Each route card SHALL have an actions menu button, always visible, that opens the actions allowed for that route: Copy URL and QR Code always; Edit, Move and Delete unless the workspace is read-only, with Move only when there is another workspace the route can be moved to; and, for the Owner, Swap for a route suspended by the plan. The menu SHALL NOT offer Unblock; a blocked route's card SHALL instead say that only an administrator can lift the block. Opening the menu SHALL NOT open the route.

#### Scenario: Actions on an active route
- **GIVEN** a workspace that is not read-only, an active route, and a second workspace of the same Owner in which the user is Owner or Admin
- **WHEN** the user opens that card's actions menu
- **THEN** it offers Copy URL, QR Code, Edit, Move and Delete, and the URL stays `/routes`

#### Scenario: Read-only workspace
- **GIVEN** a workspace suspended by the Owner's plan
- **WHEN** the user opens a card's actions menu
- **THEN** it offers Copy URL and QR Code only

#### Scenario: Actions on a blocked route
- **GIVEN** a workspace that is not read-only and a route blocked by a safety check
- **WHEN** the Owner opens that card's actions menu
- **THEN** it offers Copy URL, QR Code, Edit and Delete, and Move if there is a workspace to move to, and no Unblock, and the card says only an administrator can lift the block

#### Scenario: Nowhere to move to
- **GIVEN** the Owner's only workspace
- **WHEN** they open a card's actions menu
- **THEN** it doesn't offer Move

### Requirement: Fixed values shown as text when editing
The edit route form SHALL show the workspace, domain and short link as plain text rather than disabled fields, and SHALL say once that the domain and short link cannot be changed after creation and that the workspace is changed with Move.

#### Scenario: Edit a route
- **WHEN** a member opens `/routes/<id>/edit`
- **THEN** the workspace, domain and link are readable text, and the destination is an editable field

## ADDED Requirements

### Requirement: Move a route
Move SHALL open a dialog that lists the workspaces the route can be moved to. After moving, the route SHALL leave the list, and the dashboard SHALL say where it went. The current workspace SHALL stay selected.

#### Scenario: Move from the list
- **GIVEN** "Launch" is the current workspace
- **WHEN** the user moves the route `spring` to "Marketing"
- **THEN** a message says that `spring` is now in "Marketing", the list no longer shows it, and "Launch" is still selected

#### Scenario: Move refused
- **WHEN** the API refuses the move
- **THEN** the dialog stays open and shows the reason

### Requirement: Route that is not in the current workspace
Opening the address of a route that is not in the current workspace SHALL show that the route isn't in this workspace and may be in another one, and offer the way back to the list. It SHALL NOT show a blank page or another route.

#### Scenario: Address from a colleague
- **GIVEN** "Launch" is the current workspace and a route is in "Marketing"
- **WHEN** the user opens `/routes/<id>` of that route
- **THEN** the page says that the route isn't in "Launch" and to switch the workspace at the top if it is in another one

#### Scenario: Switch to the right workspace
- **GIVEN** that message is shown
- **WHEN** the user selects "Marketing"
- **THEN** the route is shown
