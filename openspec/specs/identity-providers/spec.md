# identity-providers Specification

## Purpose
Lets people sign in to the Shortas web apps, and lets those apps call the API, through either Keycloak or Cognito, with the same identity, email and administrator role on both.

## Requirements

### Requirement: One identity provider per environment
Each environment SHALL use exactly one identity provider, Keycloak or Cognito, chosen by configuration. The dashboard, the admin panel and the API of an environment SHALL use the same provider. Environments on Keycloak SHALL sign in and call the API as they did before Cognito was supported.

#### Scenario: Hetzner keeps Keycloak
- **GIVEN** an environment configured for Keycloak
- **WHEN** a user signs in to the dashboard
- **THEN** they sign in on the Keycloak sign-in page and the dashboard loads their workspaces

#### Scenario: AWS uses Cognito
- **GIVEN** an environment configured for Cognito
- **WHEN** a user opens the dashboard without being signed in
- **THEN** they are sent to the Cognito sign-in page and, once signed in, the dashboard loads their workspaces

### Requirement: API accepts the environment's tokens
The API SHALL accept a bearer token only if the environment's provider issued it, its signature is valid, it has not expired, and it was issued to one of the environment's Shortas apps. On Cognito, it SHALL accept access tokens only. It SHALL refuse other tokens with unauthorized.

#### Scenario: Dashboard token on Cognito
- **GIVEN** an environment configured for Cognito
- **WHEN** the dashboard calls the API with the access token it received at sign-in
- **THEN** the request is authenticated as that user

#### Scenario: Cognito ID token
- **GIVEN** an environment configured for Cognito
- **WHEN** a client calls the API with a Cognito ID token instead of an access token
- **THEN** the request is refused with unauthorized

#### Scenario: Token for another app client
- **GIVEN** an environment configured for Cognito
- **WHEN** a client calls the API with an access token issued to an app client that is not a Shortas app
- **THEN** the request is refused with unauthorized

### Requirement: The API knows the user's email on either provider
The API SHALL know the signed-in user's email and name on either provider, including when the token itself carries no email. Everything that uses the user's email SHALL work the same on Cognito as on Keycloak: the user directory, invitations, billing and the admin audit log.

#### Scenario: Accept an invitation on Cognito
- **GIVEN** an environment configured for Cognito and an invitation sent to `ana@example.com`
- **WHEN** Ana signs in with that email and accepts the invitation
- **THEN** she joins the workspace

#### Scenario: Audit names the administrator on Cognito
- **GIVEN** an environment configured for Cognito
- **WHEN** an administrator blocks a route
- **THEN** the audit log names the administrator by email

### Requirement: System administrators on either provider
A user SHALL be a system administrator on Keycloak if they have the realm role `admin`, and on Cognito if they are a member of the group `admin`. Removing the role or group membership SHALL remove administrator access within the lifetime of the user's current token.

#### Scenario: Cognito administrator
- **GIVEN** an environment configured for Cognito and a user in the group `admin`
- **WHEN** they sign in to the admin panel
- **THEN** the overview is shown

#### Scenario: Cognito user in another group
- **GIVEN** an environment configured for Cognito and a user only in the group `user`
- **WHEN** they request the admin users list
- **THEN** the request is refused with forbidden

### Requirement: Account security without an account console
On Cognito, which has no account console, the dashboard SHALL NOT link to one. Where the dashboard offers to change the password on Keycloak, on Cognito it SHALL instead explain that the password is changed with "Forgot password" on the sign-in page.

#### Scenario: Change password on Cognito
- **GIVEN** an environment configured for Cognito
- **WHEN** a user opens the security section of Settings
- **THEN** it explains how to reset the password from the sign-in page and shows no account-console link

#### Scenario: Change password on Keycloak
- **GIVEN** an environment configured for Keycloak
- **WHEN** a user opens the security section of Settings
- **THEN** it links to the Keycloak account console's signing-in page, as before

### Requirement: Signing out ends the provider session
Signing out of the dashboard or the admin panel SHALL end the user's session with the provider, so the next visit asks them to sign in again, and SHALL return them to the app's signed-out page.

#### Scenario: Sign out on Cognito
- **GIVEN** an environment configured for Cognito and a signed-in user
- **WHEN** they sign out of the dashboard and then open it again
- **THEN** they are asked to sign in on the Cognito sign-in page
