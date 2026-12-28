# Spec Delta

## Purpose

Lets people give their own programs access to one workspace, without sharing their sign-in, and take that access away again.

## ADDED Requirements

### Requirement: Keys belong to a person and a workspace
An API key SHALL belong to the person who created it and to exactly one workspace. It SHALL act as that person in that workspace, and SHALL never allow more than their current role there allows. It SHALL never give the rights of a system administrator.

#### Scenario: Role changes
- **GIVEN** an Admin with a key that can write
- **WHEN** they become a Member and the key is used to edit a link that someone else owns
- **THEN** the request is refused with forbidden

#### Scenario: Key of a system administrator
- **WHEN** a system administrator's key is used for an administration request
- **THEN** the request is refused

### Requirement: Creating a key
A member of a workspace SHALL be able to create a key in the dashboard with a name, a permission (read-only, or read and write) and an optional expiry date. Read-only and no expiry SHALL be the defaults. A Member SHALL only be able to create read-only keys. A person SHALL have at most 10 keys per workspace, not counting expired ones.

#### Scenario: Create a key
- **WHEN** an Admin creates a key named "Newsletter" that can write
- **THEN** the key is shown and works at once

#### Scenario: Member asks to write
- **WHEN** a Member tries to create a key that can write
- **THEN** it is refused and no key is created

#### Scenario: Too many keys
- **WHEN** a person with 10 active keys in a workspace creates another one there
- **THEN** it is refused, and the message names the limit

#### Scenario: Expiry in the past
- **WHEN** a person chooses an expiry that is not in the future
- **THEN** it is refused and no key is created

### Requirement: The secret is shown once
The full key SHALL be shown only in the answer to creating or rotating it. The system SHALL keep only a hash of its secret, and SHALL NOT write the key to logs.

#### Scenario: Opening the page again
- **WHEN** a person returns to the list after creating a key
- **THEN** they see its name and first characters, and no way to show the full key

### Requirement: List of keys
The dashboard SHALL list a workspace's keys with name, first characters, permission, creator, creation, expiry and approximate last use. Owners and Admins SHALL see all keys of the workspace, Members only their own.

#### Scenario: Owner reviews keys
- **WHEN** the Owner opens the list
- **THEN** they see the keys of every member, with who created each one

#### Scenario: Member opens the list
- **WHEN** a Member opens the list
- **THEN** they see only their own keys

### Requirement: Rotation
The creator of a key SHALL be able to rotate it, which issues a new secret and keeps name, permission and expiry. The old secret SHALL work for 24 more hours, or stop at once if the creator chooses so. At most one old secret SHALL work at a time. Nobody else SHALL be able to rotate the key.

#### Scenario: Rotate without interruption
- **WHEN** a key is rotated with the overlap
- **THEN** the old and the new key both work for 24 hours, and after that only the new one

#### Scenario: Rotate after a leak
- **WHEN** a key is rotated without the overlap
- **THEN** the old key is refused from then on

#### Scenario: Rotated twice within a day
- **WHEN** a key is rotated again while an old secret still works
- **THEN** that oldest secret stops at once

#### Scenario: Owner tries to rotate a member's key
- **WHEN** the Owner tries to rotate a key someone else created
- **THEN** it is refused, and the key keeps working

### Requirement: Revoking
The creator of a key, and the Owner and Admins of its workspace, SHALL be able to revoke it. A revoked key SHALL be refused at once and cannot be restored.

#### Scenario: Admin revokes a member's key
- **WHEN** an Admin revokes a key that a Member created
- **THEN** the next request with it is refused

### Requirement: When keys stop working
A key SHALL stop working when it expires. The keys of a person for a workspace SHALL be deleted when they leave or are removed from it, and all keys of a workspace when it is deleted. While a person is blocked, or has not accepted the current Terms, their keys SHALL be refused like their other requests.

#### Scenario: Removed and invited again
- **WHEN** a person is removed from a workspace and joins it again
- **THEN** their earlier keys still don't work

#### Scenario: Blocked user
- **WHEN** a system administrator blocks a person who has a key
- **THEN** requests with it are refused with account suspended within 30 seconds

#### Scenario: New Terms
- **WHEN** a key's creator has not accepted the current Terms
- **THEN** its requests are refused with `TERMS_NOT_ACCEPTED`, and work again after they accept

### Requirement: API access follows the Owner's plan
Creating, rotating and using a key SHALL need the `api` entitlement of the workspace's Owner, whatever the plan of the key's creator. Without it, requests SHALL be refused with upgrade required naming `api`. Keys SHALL be kept, SHALL stay possible to list and revoke, and SHALL work again when the entitlement returns.

#### Scenario: Teammate on Free
- **WHEN** an Admin on the Free plan creates a key in a workspace whose Owner is on Agency
- **THEN** the key is created and works

#### Scenario: Owner downgrades
- **WHEN** the Owner moves from Pro to Free
- **THEN** requests with the workspace's keys are refused with upgrade required naming `api`

#### Scenario: Owner upgrades again
- **WHEN** the Owner returns to Pro
- **THEN** the same keys work without being created again

### Requirement: Keys can't manage keys
Managing keys SHALL need a signed-in user. A request to create, list, rotate or revoke keys that is made with a key SHALL be refused.

#### Scenario: Leaked key
- **WHEN** someone uses a leaked key to create another key
- **THEN** the request is refused and no key is created
