# Spec Delta

## MODIFIED Requirements

### Requirement: Administrator-only access
The admin panel SHALL be a separate web app from the dashboard and SHALL be usable only by system administrators: users with the Keycloak realm role `admin`, or members of the Cognito group `admin`, depending on the environment's identity provider. Every admin API endpoint SHALL refuse other callers with forbidden. Being an Owner or Admin of a workspace SHALL NOT grant access.

#### Scenario: Administrator signs in
- **WHEN** a system administrator signs in to the admin panel
- **THEN** the overview is shown

#### Scenario: Ordinary user signs in
- **WHEN** a user who is not a system administrator signs in to the admin panel
- **THEN** the panel shows that access is restricted to administrators and loads no data

#### Scenario: Workspace admin calls the admin API
- **WHEN** a user who is Admin of a workspace but not a system administrator requests the admin users list
- **THEN** the request is refused with forbidden

#### Scenario: Admin panel on AWS
- **GIVEN** an environment on AWS, configured for Cognito
- **WHEN** a member of the Cognito group `admin` opens the admin panel's address
- **THEN** they sign in through Cognito and the overview is shown
