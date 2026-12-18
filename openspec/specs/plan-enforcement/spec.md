# plan-enforcement Specification

## Purpose

Applies the owner's entitlements: refuses actions beyond them, suspends existing resources that exceed a reduced plan, restores them when the plan allows, and lets owners choose which resources stay active.

## Requirements

### Requirement: Upgrade required response
An action refused because of an entitlement SHALL fail with a distinct upgrade-required error that names the entitlement key, its current value and, for limits, the current usage.

#### Scenario: Refused action
- **WHEN** an action is refused because of the `custom_domains` limit
- **THEN** the response is an upgrade-required error naming `custom_domains`, the limit and the usage

### Requirement: Custom domain limit
Adding a custom domain SHALL be refused when the owner already has as many domains as their `custom_domains` limit allows, counting both active and suspended domains. Shared domains SHALL NOT count.

#### Scenario: At the limit
- **WHEN** a user with a limit of 1 who owns 1 custom domain adds another
- **THEN** the request is refused with upgrade required

#### Scenario: Shared domains
- **WHEN** a user with a limit of 0 creates routes on a shared domain
- **THEN** the routes are created

### Requirement: Workspace limit
Creating a workspace SHALL be refused when the user already owns as many workspaces as their `workspaces` limit allows. The personal workspace created for each user SHALL NOT count and SHALL never be suspended.

#### Scenario: At the limit
- **WHEN** a user with a limit of 1 who owns their personal workspace and 1 other workspace creates another
- **THEN** the request is refused with upgrade required

#### Scenario: Personal workspace with a limit of zero
- **WHEN** a user with a limit of 0 signs in for the first time
- **THEN** their personal workspace is created and usable

### Requirement: Workspace member limit
Inviting someone to a workspace SHALL be refused when its members other than the Owner, plus pending invitations, already reach the Owner's `workspace_members` limit.

#### Scenario: At the limit
- **WHEN** a workspace whose Owner's limit is 2 has 1 member and 1 pending invitation, and an Admin invites another person
- **THEN** the invitation is refused with upgrade required

#### Scenario: Accepting an invitation over the limit
- **WHEN** an invitation is accepted after the Owner's limit was reduced below the current member count
- **THEN** the acceptance is refused with upgrade required and the invitation stays pending

### Requirement: Conversions entitlement
Creating or activating a conversion SHALL be refused in a workspace whose Owner does not have the `conversions` entitlement.

#### Scenario: Entitlement off
- **WHEN** an Admin creates a conversion in a workspace whose Owner lacks `conversions`
- **THEN** the request is refused with upgrade required

### Requirement: Suspension after a plan change
When an owner's plan or grants change, the system SHALL suspend the resources that exceed the new entitlements and restore any plan-suspended resources the new entitlements allow. This SHALL complete within 5 minutes, including propagation to the redirect service.

#### Scenario: Downgrade over a domain limit
- **WHEN** an owner with 4 custom domains moves to a plan allowing 1
- **THEN** 3 domains are suspended and the routes on them stop redirecting

#### Scenario: Upgrade
- **WHEN** that owner moves back to a plan allowing 5
- **THEN** all 4 domains are active again and their routes redirect

#### Scenario: Conversions turned off
- **WHEN** an owner loses the `conversions` entitlement
- **THEN** every active conversion in their workspaces stops accepting events and stops adding click IDs to redirects

#### Scenario: Upgrade over a route limit
- **WHEN** an owner with 30 plan-suspended routes moves to a plan with unlimited routes
- **THEN** all their routes not otherwise blocked redirect again within 5 minutes

### Requirement: Oldest resources stay active
When resources of one kind exceed a limit, the oldest ones up to the limit SHALL stay active and the newer ones SHALL be suspended, unless the owner has chosen otherwise through a swap.

#### Scenario: Oldest kept
- **WHEN** domains created in January, March and June exceed a limit of 2
- **THEN** the June domain is suspended

### Requirement: Swap suspended resources
An owner SHALL be able to make a plan-suspended resource active by naming an active resource of the same kind to suspend in its place. That choice SHALL persist through later plan changes.

#### Scenario: Swap a domain
- **WHEN** an owner swaps the suspended June domain with the active January domain
- **THEN** the June domain is active, the January domain is suspended, and the routes on each follow

#### Scenario: Choice persists
- **WHEN** that owner's limit later rises from 2 to 3 and then falls back to 2
- **THEN** the January domain is the one suspended again

### Requirement: Plan suspension is separate from user state
Suspending or restoring a resource because of the plan SHALL NOT change any state the user set. Restoring SHALL return the resource to the state it had before suspension.

#### Scenario: Paused conversion stays paused
- **WHEN** a user pauses a conversion, loses the `conversions` entitlement and later regains it
- **THEN** the conversion is still paused

#### Scenario: Route unblock does not bypass suspension
- **WHEN** a system administrator unblocks a route on a plan-suspended domain
- **THEN** the route still does not redirect until the domain is restored

### Requirement: Behavior of suspended resources
Suspended resources SHALL stay visible to their workspace members and marked as suspended by plan. Routes on a suspended domain SHALL be served as blocked. A suspended workspace SHALL be read-only. A suspended membership SHALL not grant access to the workspace.

#### Scenario: Suspended workspace
- **WHEN** an Admin tries to create or edit a route in a plan-suspended workspace
- **THEN** the request is refused with upgrade required and existing routes keep redirecting

#### Scenario: Suspended member
- **WHEN** a member whose membership is plan-suspended opens the workspace
- **THEN** access is denied with upgrade required

### Requirement: Route limit
Creating routes SHALL be refused when the routes in all workspaces the owner owns, counting active and plan-suspended routes, would exceed the owner's `routes` limit. A bulk create or import that would exceed the limit SHALL be refused as a whole. A route's variants SHALL NOT count separately.

#### Scenario: At the limit
- **WHEN** an Admin creates a route in a workspace whose Owner has a `routes` limit of 50 and 50 routes across their workspaces
- **THEN** the request is refused with upgrade required naming `routes`, the limit and the usage

#### Scenario: Bulk create over the limit
- **WHEN** an owner with a limit of 50 and 45 routes imports 10 routes
- **THEN** the import is refused with upgrade required and no route is created

#### Scenario: Routes counted across workspaces
- **WHEN** an owner with a limit of 10 has 6 routes in their personal workspace and 4 in another workspace they own
- **THEN** creating a route in either workspace is refused with upgrade required

### Requirement: Suspended routes
A plan-suspended route SHALL be served as blocked and SHALL stay visible, editable and deletable, marked as suspended by plan. A system administrator unblocking it SHALL NOT make it redirect until the plan restores it, and restoring it SHALL keep any block a safety check or a system administrator set.

#### Scenario: Downgrade over the route limit
- **WHEN** an owner with 80 routes moves to a plan allowing 50
- **THEN** the 30 newest routes stop redirecting and show as suspended by plan

#### Scenario: Restored route keeps a safety block
- **WHEN** a route blocked by a safety check is plan-suspended and later restored
- **THEN** the route is still blocked for the safety reason

#### Scenario: Swap a route
- **WHEN** an owner swaps a suspended route with an active route
- **THEN** the suspended route redirects again and the active route is suspended in its place

#### Scenario: Restored route keeps an administrator block
- **WHEN** a route blocked by a system administrator is plan-suspended and later restored
- **THEN** the route is still blocked by the administrator

### Requirement: Deleting a route frees its place
When a route of an owner who has plan-suspended routes is deleted, the system SHALL restore suspended routes, oldest first, until the owner's active routes reach the limit again.

#### Scenario: Delete an active route
- **WHEN** an owner at a limit of 50 with 50 active and 3 suspended routes deletes an active route
- **THEN** the oldest suspended route redirects again within 5 minutes and 2 routes stay suspended

### Requirement: Monthly click limit does not affect redirects
The `monthly_clicks` limit SHALL count clicks on the owner's routes since the start of the current calendar month in UTC. Reaching or passing it SHALL NOT stop, slow or block redirects, and SHALL NOT stop clicks from being recorded.

#### Scenario: Traffic over the limit
- **WHEN** an owner with a limit of 10,000 receives a 12,000th click this month
- **THEN** the click is redirected and recorded like any other click

### Requirement: Analytics refused over the click limit
While an owner's clicks this month exceed their `monthly_clicks` limit, requests for click or conversion analytics scoped to their routes or workspaces SHALL be refused with upgrade required naming `monthly_clicks`, the limit and the usage. Analytics SHALL be available again, including for the past, once the month resets or the limit rises above the usage.

#### Scenario: Over the limit
- **WHEN** a member requests workspace analytics while the workspace Owner has 12,000 clicks this month on a limit of 10,000
- **THEN** the request is refused with upgrade required naming `monthly_clicks`

#### Scenario: At the limit
- **WHEN** the owner's clicks this month equal their limit
- **THEN** analytics are still available

#### Scenario: Month resets
- **WHEN** a new calendar month starts in UTC for an owner who was over the limit
- **THEN** all of their analytics, including the previous month's, are available again

#### Scenario: Limit raised
- **WHEN** an admin grants that owner a `monthly_clicks` value of 20,000
- **THEN** analytics are available on the next request

#### Scenario: Analytics of another owner unaffected
- **WHEN** a user is over their own click limit and opens a workspace whose Owner is under theirs
- **THEN** analytics in that workspace are available
