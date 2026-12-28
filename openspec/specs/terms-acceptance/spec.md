# terms-acceptance Specification

## Purpose
Makes sure that everyone who uses a Shortas account has agreed to the current Terms, and that Shortas can show who agreed to which version and when.

## Requirements

### Requirement: Terms are accepted before use
After sign-in, the dashboard SHALL ask a user who has not accepted the current Terms to do so before showing anything else. This SHALL apply to new users, invited members and existing users alike, on either identity provider.

#### Scenario: New user
- **WHEN** a user signs in to the dashboard for the first time
- **THEN** they are asked to accept the Terms before the setup starts

#### Scenario: Invited member
- **GIVEN** a user who has not accepted the Terms
- **WHEN** they sign in from an invitation link and accept the Terms
- **THEN** they return to that invitation

#### Scenario: Already accepted
- **GIVEN** a user who accepted the current Terms
- **WHEN** they sign in again, on any device
- **THEN** they are not asked

#### Scenario: Buying a plan
- **GIVEN** a new user who chose a paid plan on the landing page
- **WHEN** they sign up and accept the Terms
- **THEN** they are still led to the plan they chose

### Requirement: Agreeing is a deliberate act
The acceptance screen SHALL link to the Terms, the data processing agreement and the privacy policy. It SHALL ask for agreement to the Terms, including the data processing agreement, with a control that is not chosen in advance. The privacy policy SHALL be shown as information, not as something to agree to.

#### Scenario: Nothing chosen
- **WHEN** a user has not ticked the box
- **THEN** they cannot continue, and the screen says what is needed

#### Scenario: User does not agree
- **WHEN** a user does not want to accept the Terms
- **THEN** they can sign out from the screen, and nothing is recorded

### Requirement: Acceptance is recorded
The system SHALL record each acceptance with the user, the version of the Terms and the time. A record SHALL NOT be changed or removed by later acceptances. Accepting the same version twice SHALL keep the first record.

#### Scenario: Accept
- **WHEN** a user accepts version `2027-01-15`
- **THEN** a record with that user, that version and the current time exists

#### Scenario: Version changed meanwhile
- **GIVEN** a user has the acceptance screen open for one version
- **WHEN** a new version becomes current and the user then accepts the old one
- **THEN** the acceptance is refused as a conflict and the screen shows the new version

### Requirement: The API refuses users who have not accepted
Until a user accepts the current Terms, the API SHALL refuse their requests with forbidden and the code `TERMS_NOT_ACCEPTED`. Reading their own profile and accepting the Terms SHALL stay possible.

#### Scenario: Create a route without accepting
- **WHEN** a user who has not accepted the Terms tries to create a route
- **THEN** the request is refused with `TERMS_NOT_ACCEPTED` and no route is created

#### Scenario: Right after accepting
- **WHEN** a user accepts the Terms and then loads their workspaces
- **THEN** the request succeeds without delay

#### Scenario: Blocked user
- **GIVEN** a user blocked by an administrator who has not accepted the Terms
- **WHEN** they call the API
- **THEN** the request is refused because the account is suspended

### Requirement: AI assistants need accepted Terms
A call to the MCP server by a user who has not accepted the current Terms SHALL be refused with a message that tells them to open the dashboard to accept the Terms, with its address.

#### Scenario: Assistant of a new user
- **GIVEN** a user who signed up while connecting an assistant and never opened the dashboard
- **WHEN** the assistant calls a tool
- **THEN** the call is refused, and the message contains the dashboard's address

### Requirement: Links keep working
Whether an owner has accepted the Terms SHALL NOT affect their short links, their domains, the recording of clicks and conversions, or their subscription.

#### Scenario: New version of the Terms
- **GIVEN** a user with 40 routes who has not accepted a new version
- **WHEN** visitors open those routes
- **THEN** they are redirected as before, and their clicks are recorded

### Requirement: Administration is not blocked
Requests of system administrators to the administration API SHALL NOT require accepted Terms.

#### Scenario: Administrator without acceptance
- **GIVEN** a system administrator who has not accepted the Terms
- **WHEN** they open the admin panel
- **THEN** it works as before

### Requirement: Asking again after a material change
When a new version of the Terms is made current, users SHALL be asked to accept it the next time they use the dashboard, including in tabs that are already open. A correction that does not change the meaning SHALL be possible without asking again.

#### Scenario: Open tab
- **GIVEN** a user with the dashboard open when a new version becomes current
- **WHEN** the dashboard makes its next request
- **THEN** the acceptance screen is shown, saying that the Terms have changed

#### Scenario: Typing mistake
- **WHEN** a typing mistake in the Terms is corrected
- **THEN** nobody is asked again

### Requirement: Environments without Terms
An environment in which no Terms version is configured SHALL NOT ask for acceptance or refuse any request because of it.

#### Scenario: Local setup
- **WHEN** a developer signs in to a local setup without a Terms version
- **THEN** the dashboard opens as before
