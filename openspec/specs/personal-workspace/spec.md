# personal-workspace Specification

## Purpose
Ensures every user owns a personal workspace of their own, whatever other workspaces, including other users' personal workspaces, they have been invited into.

## Requirements

### Requirement: A user's personal workspace is one they own
The system SHALL treat a user as having a personal workspace only when they own a personal workspace. Membership of a personal workspace owned by someone else SHALL NOT count as the user having one.

#### Scenario: Member of someone else's personal workspace only
- **WHEN** Bob's only workspace is Alice's personal workspace, which he joined through an invitation
- **THEN** the initialization status reports that Bob needs initialization

#### Scenario: Owner of a personal workspace
- **WHEN** Bob owns a personal workspace and is also a member of Alice's personal workspace
- **THEN** the initialization status reports that Bob does not need initialization

### Requirement: Initialization creates the user's own personal workspace
Initializing a user who owns no personal workspace SHALL create one owned by them, even when they already belong to other personal or team workspaces. Initializing a user who already owns one SHALL create none and SHALL return the one they own.

#### Scenario: Invited into another user's personal workspace before signing up
- **WHEN** Bob signs up through an invitation to Alice's personal workspace, accepts it and is then initialized
- **THEN** Bob owns a new personal workspace and is still a member of Alice's

#### Scenario: Initialization returns the owned workspace
- **WHEN** Bob owns a personal workspace, is a member of Alice's, and is initialized again
- **THEN** no workspace is created and the response names Bob's own personal workspace

#### Scenario: Previously affected user returns
- **WHEN** a user who joined someone else's personal workspace before this fix, and so owns none, next loads the dashboard
- **THEN** they are taken through setup, which creates a personal workspace owned by them
