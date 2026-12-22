# route-blocking Specification

## Purpose

Defines who can block and unblock a route, how a block set by an administrator coexists with safety blocks and plan suspension, and what route owners and visitors see.

## Requirements

### Requirement: Only administrators unblock routes
A blocked route SHALL be unblocked only by a system administrator. The system SHALL offer route owners and workspace members no way to unblock a route, through the dashboard, the API or the MCP server, whatever the reason it was blocked.

#### Scenario: Owner tries to unblock through the API
- **GIVEN** a route blocked by a safety check
- **WHEN** its workspace Owner sends an unblock request for it
- **THEN** the request is refused and the route stays blocked

#### Scenario: Administrator unblocks a safety block
- **GIVEN** a route blocked by a safety check whose destination is no longer on the threat list
- **WHEN** an administrator unblocks it with a reason
- **THEN** the route redirects again and the unblock is recorded in the audit log

### Requirement: Administrator blocks a route
A system administrator SHALL be able to block any route with a reason. The route SHALL stop redirecting within one minute, and its variants SHALL be blocked with it. The block SHALL be kept apart from the route's own status, so a safety check passing or the plan restoring the route SHALL NOT lift it.

#### Scenario: Block a phishing route
- **WHEN** an administrator blocks an active route with the reason "phishing report"
- **THEN** visitors no longer reach its destination and the route shows as blocked by an administrator

#### Scenario: Safety check passes on an administrator-blocked route
- **GIVEN** a route blocked by an administrator
- **WHEN** its regular safety check finds no threat
- **THEN** the route stays blocked

#### Scenario: Plan restores an administrator-blocked route
- **GIVEN** a route that is both plan-suspended and blocked by an administrator
- **WHEN** the owner's plan allows the route again
- **THEN** the route stays blocked by the administrator

### Requirement: Administrator unblocks a route
Unblocking a route SHALL lift both an administrator's block and a safety block on it. The route SHALL then redirect unless it is suspended by plan or its owner is blocked. Unblocking SHALL NOT exempt the route from later safety checks, except that the threats an administrator approved by lifting a safety block SHALL NOT block it again.

#### Scenario: Unblock a route that is still suspended by plan
- **GIVEN** a route blocked by an administrator and suspended by plan
- **WHEN** an administrator unblocks it
- **THEN** it still does not redirect, and shows as suspended by plan

#### Scenario: Destination still unsafe
- **GIVEN** an administrator lifted a route's safety block, approving its flagged destination
- **WHEN** the route's next regular safety check finds the same threat at the same address
- **THEN** the route keeps redirecting

#### Scenario: Only an administrator's block lifted
- **GIVEN** a route blocked by an administrator that has no safety block, whose destination was since added to the threat list
- **WHEN** an administrator unblocks it and the next regular safety check runs
- **THEN** the route is blocked by the safety check

### Requirement: Owners see why a route is blocked
The dashboard SHALL show a blocked route as blocked with its reason (the threat type, "blocked by an administrator" or "suspended by plan") and SHALL tell the owner that only an administrator can lift a block. The administrator's free-text reason SHALL NOT be shown to the owner.

#### Scenario: Owner views an administrator-blocked route
- **WHEN** the owner opens a route blocked by an administrator
- **THEN** it is marked as blocked by an administrator, with a note to contact support, and no Unblock action is offered

#### Scenario: Owner edits an administrator-blocked route
- **GIVEN** a route blocked by an administrator in a workspace that is not read-only
- **WHEN** its owner changes its destination
- **THEN** the change is saved and the route stays blocked

### Requirement: Visitors of a blocked route
A visitor of a route blocked by an administrator SHALL see the blocked page, served by the pages service with the reason `admin`, and SHALL NOT be redirected.

#### Scenario: Visit an administrator-blocked route
- **WHEN** a visitor opens the short URL of a route blocked by an administrator
- **THEN** the blocked page is shown and no redirect happens
