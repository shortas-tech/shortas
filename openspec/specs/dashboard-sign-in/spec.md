# dashboard-sign-in Specification

## Purpose
Gets visitors who open the dashboard to the right place without detours: into the dashboard when they have a session, and otherwise to the sign-in or register form and then to the page they wanted. This works the same with Keycloak and Cognito.

## Requirements

### Requirement: Opening the dashboard leads straight to sign-in
When a visitor without a session opens a dashboard page that needs one, the dashboard SHALL send them to the provider's sign-in form without showing a page of its own that they have to click through. After signing in, they SHALL reach the page they opened. A visitor who still has a session with the provider SHALL reach that page without entering anything.

#### Scenario: No session
- **WHEN** a visitor without a session opens the dashboard
- **THEN** the sign-in form appears without any click

#### Scenario: Link to a page
- **WHEN** a visitor without a session opens `/ai` and signs in
- **THEN** they are on `/ai`

#### Scenario: Session from another tab
- **GIVEN** a browser tab in which the dashboard found no session earlier
- **WHEN** the user signs in to the dashboard in a second tab and then opens it again in the first
- **THEN** the dashboard opens in the first tab without asking them to sign in

#### Scenario: Going back
- **WHEN** a visitor comes from the landing page, sees the sign-in or register form and goes back once in the browser
- **THEN** they are on the landing page again

### Requirement: Direct way to the register form
The dashboard SHALL have an address, `/signup`, that leads visitors without a session to the provider's register form, and visitors with a session to the dashboard. The form SHALL offer a way to the sign-in form. After registering, the user SHALL be signed in to the dashboard.

#### Scenario: New visitor
- **WHEN** a visitor without a session opens `/signup`
- **THEN** the register form appears without any click

#### Scenario: Already signed in
- **WHEN** a user with a session opens `/signup`
- **THEN** the dashboard opens, and no register form appears

#### Scenario: Account exists already
- **WHEN** a visitor on the register form chooses to sign in instead, and does so
- **THEN** the dashboard opens

#### Scenario: Cognito
- **GIVEN** an environment configured for Cognito
- **WHEN** a visitor without a session opens `/signup`
- **THEN** the register form of Cognito appears

### Requirement: Signed-out page only after a session
The dashboard SHALL show its signed-out page only after a user signed out, or when their session ended while they used the dashboard. That page SHALL NOT send them to sign in until they ask for it.

#### Scenario: Signing out
- **WHEN** a user signs out
- **THEN** they see the signed-out page, and it stays until they choose to sign in

#### Scenario: Session ended
- **WHEN** a user's session has ended and they do something in the open dashboard
- **THEN** they see the signed-out page

### Requirement: Failed sign-in stops with a message
When the provider can't be reached or an attempt to sign in or register fails, the dashboard SHALL say so and offer to try again. It SHALL NOT start another attempt by itself.

#### Scenario: Attempt fails
- **WHEN** a visitor comes back from the provider with an error or an outdated attempt
- **THEN** they see that signing in did not work, with a way to try again, and are not sent back to the provider by themselves

#### Scenario: Provider unreachable
- **WHEN** a visitor without a session opens the dashboard while the provider can't be reached
- **THEN** they see that sign-in is unavailable, with a way to try again

### Requirement: Invitations are readable without signing in
An invitation page SHALL show the invitation to visitors without a session, and SHALL send them to sign in only when they choose to accept.

#### Scenario: Invited visitor without a session
- **WHEN** a visitor without a session opens an invitation link
- **THEN** they see who invited them to which workspace, and no sign-in form appears until they choose to accept
