# workspace-routes Specification

## Purpose
Defines how routes belong to workspaces, so that every route can be found, is shown to the right people, and never outlives the workspace it is managed in.

## ADDED Requirements

### Requirement: Every route belongs to a workspace
A route SHALL always belong to exactly one existing workspace, whichever way it is created: in the dashboard, through the public API or by an AI assistant. Its Owner SHALL be the Owner of that workspace.

#### Scenario: Created by an Admin
- **WHEN** an Admin creates a route in Alice's workspace
- **THEN** the route belongs to that workspace, Alice is its Owner, and the Admin is recorded as its creator

#### Scenario: Workspace deleted meanwhile
- **WHEN** a workspace is deleted while a member is creating a route in it
- **THEN** either the route is created and the deletion is refused, or the workspace is deleted and no route is created

### Requirement: Requests name the workspace
In the dashboard's API, every request for routes, clicks or click statistics SHALL name one workspace in its path. The API SHALL offer no answer that covers several workspaces.

#### Scenario: Listing routes
- **WHEN** a member of workspaces A and B lists the routes of A
- **THEN** only routes of A are returned, whoever created them

#### Scenario: Former address
- **WHEN** `GET /api/v1/routes` is requested
- **THEN** the answer is 404 and contains no routes

#### Scenario: Workspace in the body
- **WHEN** a route is created with `workspace_id` in its properties
- **THEN** the answer is 400 naming `workspace_id`, and no route is created

### Requirement: The workspace decides who can reach a route
Members of a route's workspace SHALL be able to read the route and its statistics, and only the Owner and Admins SHALL be able to change it. A request for a workspace the caller doesn't belong to SHALL be answered with 403. A route that is not in the named workspace SHALL be answered with 404, even if the caller can reach it in another workspace.

#### Scenario: Not a member
- **WHEN** someone requests the routes of a workspace they don't belong to
- **THEN** the answer is 403

#### Scenario: Route of another workspace
- **GIVEN** the caller belongs to A and B, and a route is in B
- **WHEN** they read, change or delete the route, or read its statistics, under A
- **THEN** the answer is 404 and nothing changes

#### Scenario: Several routes, one from elsewhere
- **WHEN** routes are deleted together under A and one of them is in B
- **THEN** the answer is 404 and none is deleted

#### Scenario: Member without write access
- **WHEN** a member with the role User changes a route
- **THEN** the answer is 403 and the route is unchanged

### Requirement: Moving a route
The Owner and Admins SHALL be able to move a route to another workspace of the same Owner in which they are Owner or Admin. The short link, destination and Owner SHALL stay the same. Conversions of the new workspace SHALL cover the route from then on, and those of the old one SHALL not.

#### Scenario: Move
- **WHEN** an Owner moves `go.acme.com/spring` from "Launch" to "Marketing"
- **THEN** the route is listed in "Marketing" and not in "Launch", and the link keeps redirecting without interruption

#### Scenario: Conversion that lists the route
- **GIVEN** a conversion of the old workspace that covers only this route and one other
- **WHEN** the route is moved
- **THEN** the conversion covers only the other route, and saving it again succeeds

#### Scenario: Workspace of another Owner
- **WHEN** an Admin of Alice's and Bob's workspaces moves a route from Alice's to Bob's
- **THEN** the request is refused with 400, the message says that both workspaces need the same Owner, and the route stays

#### Scenario: Not an Admin in the target
- **WHEN** an Admin moves a route to a workspace in which they are a User or not a member
- **THEN** the answer is 403 and the route stays

#### Scenario: Read-only workspace
- **WHEN** either workspace is suspended by the Owner's plan
- **THEN** the move is refused with upgrade required

### Requirement: A workspace with routes is not deleted
Deleting a workspace that has routes SHALL be refused with 409. The message SHALL say how many routes it has and that they have to be moved or deleted first. Blocked and suspended routes SHALL count too. Nothing SHALL change.

#### Scenario: Workspace with routes
- **WHEN** the Owner deletes a workspace with 3 routes, one of them blocked
- **THEN** the dashboard shows that 3 routes have to be moved or deleted first, and the workspace, its members, its conversions and its API keys are unchanged

#### Scenario: Empty workspace
- **WHEN** the Owner deletes a workspace without routes that has a conversion and an API key
- **THEN** the workspace, the conversion and the key are deleted
