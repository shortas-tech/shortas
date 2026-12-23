# workspace-invitations Specification

## Purpose
Defines what happens when a workspace invitation is accepted, including how the person who sent it learns that the invitee joined.

## Requirements

### Requirement: Inviter is told when an invitee joins
When an invitee accepts an invitation and becomes a member of the workspace, the system SHALL deliver an in-app notification to the user who sent the invitation. It SHALL say that the invitee joined, naming the invitee (by name, or by email when they have no name) and the workspace. The system SHALL NOT send an email for it.

#### Scenario: Invitee accepts from the notification bell
- **WHEN** Alice invites Bob to "Marketing" and Bob accepts from his notification bell
- **THEN** Alice's notification bell shows that Bob joined "Marketing"

#### Scenario: Invitee accepts from the email link
- **WHEN** Alice invites bob@example.com, who has no name set, and he accepts through the link in the invitation email
- **THEN** Alice's notification bell shows that bob@example.com joined the workspace

#### Scenario: No email for the joined notification
- **WHEN** an invitee accepts an invitation
- **THEN** the inviter receives no email about it

### Requirement: No joined notification without a new membership
The system SHALL NOT notify the inviter when accepting an invitation adds no one to the workspace, such as when the invitee is already a member or the acceptance is refused.

#### Scenario: Invitee is already a member
- **WHEN** an invitee who is already a member of the workspace accepts an invitation to it
- **THEN** the inviter receives no joined notification

#### Scenario: Acceptance refused by the member limit
- **WHEN** an invitee accepts but the workspace has reached its member limit, so the invitation stays pending
- **THEN** the inviter receives no joined notification

#### Scenario: Invitation already accepted
- **WHEN** an invitee accepts the same invitation a second time, from another tab
- **THEN** the inviter receives only the one joined notification from the first acceptance
