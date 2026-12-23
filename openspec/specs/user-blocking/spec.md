# user-blocking Specification

## Purpose

Lets system administrators stop a malicious user at once: their links stop working and their account can no longer change anything, while staying reversible and visible to the user.

## Requirements

### Requirement: Administrator blocks a user
A system administrator SHALL be able to block any user except another system administrator or themselves, with a reason. The block SHALL take effect within one minute and SHALL be stored by the system itself, without changing the user's sign-in account.

#### Scenario: Block a spammer
- **WHEN** an administrator blocks a user with the reason "spam campaign"
- **THEN** the user shows as blocked in the users list with that reason, the date and the administrator who blocked them

#### Scenario: Block an administrator
- **WHEN** an administrator tries to block a user who is a system administrator (the Keycloak realm role `admin`, or membership of the Cognito group `admin`)
- **THEN** the request is refused and nothing changes

### Requirement: A blocked user's routes stop redirecting
While a user is blocked, every route in every workspace that user owns SHALL be served as blocked, whoever created the route. Routes in workspaces the user is only a member of SHALL NOT be affected. The routes' own statuses SHALL NOT change.

#### Scenario: Owned workspace
- **GIVEN** a user who owns a workspace with 40 routes
- **WHEN** an administrator blocks the user
- **THEN** none of the 40 routes redirects and visitors see the blocked page

#### Scenario: Shared workspace
- **GIVEN** a blocked user who is a Member of a workspace owned by someone else
- **WHEN** a visitor opens a route in that workspace
- **THEN** the route redirects as usual

### Requirement: A blocked user's API access is suspended
While a user is blocked, the API SHALL refuse every request they make with forbidden and a code saying the account is suspended, except reading their own profile. They SHALL still be able to sign in. The dashboard SHALL show them that the account is suspended and how to contact support.

#### Scenario: Blocked user creates a route
- **WHEN** a blocked user tries to create a route
- **THEN** the request is refused with account suspended and no route is created

#### Scenario: Blocked user opens the dashboard
- **WHEN** a blocked user signs in to the dashboard
- **THEN** the dashboard shows that the account is suspended and loads no workspace data

#### Scenario: Blocked user uses the MCP server
- **WHEN** a blocked user calls any MCP tool
- **THEN** the call is refused with account suspended

### Requirement: Administrator unblocks a user
Unblocking a user SHALL restore their API access, and their routes SHALL be served by their own status again within one minute. Routes blocked by an administrator or a safety check, or suspended by plan, SHALL stay so.

#### Scenario: Unblock restores routes
- **GIVEN** a blocked user whose workspace has 10 active routes and 1 route blocked by a safety check
- **WHEN** an administrator unblocks the user
- **THEN** the 10 routes redirect again and the safety-blocked route stays blocked
