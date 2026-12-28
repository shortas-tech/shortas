# plan-entitlements Specification

## Purpose

Defines plans, the entitlements each plan grants, how users get a plan and per-user grants, and how the entitlements that apply to a workspace or resource are determined.

## Requirements

### Requirement: Plans
The system SHALL store plans, each with a unique key, a name, an optional price (amount, currency and billing interval) and a value for each entitlement key. A price SHALL be informational only and SHALL NOT trigger any payment, unless billing is configured and the plan is linked to a payment product (see the `billing` specification).

#### Scenario: Plan without a price
- **WHEN** an admin creates a plan with no price
- **THEN** the plan is stored and shown without a price

#### Scenario: Plan with a price
- **WHEN** an admin creates a plan priced at 9.00 EUR per month that is not linked to a payment product
- **THEN** the plan shows that price and no charge is made to anyone

#### Scenario: Purchasable plan
- **WHEN** billing is configured and the Pro plan is linked to a payment product
- **THEN** users can pay for Pro through checkout

### Requirement: Entitlement keys
Entitlement keys SHALL be a fixed set defined by the system. Each key SHALL be either a flag (on or off) or a limit (a non-negative count, or unlimited). The keys SHALL be `conversions`, `mcp` and `api` (flags), `custom_domains`, `workspaces`, `workspace_members`, `routes` and `monthly_clicks` (limits). The seeded Pro and Agency plans SHALL have `mcp` and `api` on and the seeded Free plan SHALL have them off.

#### Scenario: Unknown key rejected
- **WHEN** an admin sets a value for a key the system does not define
- **THEN** the request is rejected and the unknown key is named

#### Scenario: Wrong value type
- **WHEN** an admin sets a count on a flag key, or a flag on a limit key
- **THEN** the request is rejected and the key is named

#### Scenario: Key missing from a plan
- **WHEN** a plan has no value for a key
- **THEN** the key resolves to its most restrictive value: off for a flag, zero for a limit

#### Scenario: New limit keys
- **WHEN** an admin sets `routes` to 50 and `monthly_clicks` to 10000 on a plan
- **THEN** both values are stored and resolved for users on that plan

#### Scenario: MCP access by plan
- **WHEN** the plans are seeded
- **THEN** Pro and Agency have `mcp` on and Free has it off, and an admin can change any of them or grant `mcp` to one user

#### Scenario: API access by plan
- **WHEN** the plans are seeded
- **THEN** Pro and Agency have `api` on and Free has it off, and an admin can change any of them or grant `api` to one user

### Requirement: Default plan
Exactly one plan SHALL be the default. A user seen by the system for the first time SHALL be assigned the default plan.

#### Scenario: First sign-in
- **WHEN** a user makes their first authenticated request
- **THEN** the user is on the default plan

#### Scenario: Changing the default
- **WHEN** an admin marks another plan as the default
- **THEN** the previous default is no longer the default and existing users keep their plans

#### Scenario: Deleting the default
- **WHEN** an admin tries to delete the default plan, or any plan that users are on
- **THEN** the deletion is refused

### Requirement: Plan assignment
Every user SHALL have exactly one plan. A user's plan SHALL be changed only by a system admin or, when billing is configured, by the user's subscription, which takes precedence over an admin's assignment (see the `billing` specification).

#### Scenario: Admin changes a plan
- **WHEN** an admin moves a user to another plan
- **THEN** the user's entitlements reflect the new plan on their next request

#### Scenario: Non-admin tries to change a plan
- **WHEN** a user who is not a system admin tries to change any user's plan directly
- **THEN** the system responds with forbidden

#### Scenario: Subscription changes a plan
- **WHEN** a user's Pro subscription becomes active
- **THEN** the user is on Pro and their entitlements reflect it on their next request

### Requirement: User grants
A system admin SHALL be able to set a grant on a user for a single entitlement key. A grant's value SHALL replace the plan's value for that key, whether it is more or less generous. Removing a grant SHALL restore the plan's value.

#### Scenario: Extra domains
- **WHEN** a user's plan allows 3 custom domains and the user has a grant of 10
- **THEN** the user may own 10 custom domains

#### Scenario: Restrictive grant
- **WHEN** a user's plan enables conversions and the user has a grant turning conversions off
- **THEN** conversions are off for that user

#### Scenario: Grant kept across plan change
- **WHEN** a user with a grant moves to another plan
- **THEN** the grant still replaces the new plan's value for its key

### Requirement: Entitlements follow the owner
A workspace's entitlements SHALL be those of its Owner. A user-owned resource SHALL use the entitlements of the user who owns it. The plan of a member acting in a workspace SHALL NOT affect what is allowed there. The exception is `mcp`: using the MCP server SHALL follow the entitlements of the user making the call, whichever workspace the call acts in (see the `mcp-server` specification).

#### Scenario: Member on a smaller plan
- **WHEN** a member whose plan lacks conversions acts in a workspace whose Owner's plan enables them
- **THEN** conversions are available to that member in that workspace

#### Scenario: Owner on a smaller plan
- **WHEN** a member whose plan enables conversions acts in a workspace whose Owner's plan lacks them
- **THEN** conversions are not available in that workspace

#### Scenario: MCP follows the caller
- **WHEN** a member whose plan lacks `mcp` uses an MCP client in a workspace whose Owner's plan has it
- **THEN** the member's tool calls are refused with upgrade required naming `mcp`

### Requirement: Plan and usage visible to users
A user SHALL be able to see their plan, the value of each entitlement after grants, and current usage for each limit. A workspace member SHALL be able to see which entitlements apply in that workspace.

#### Scenario: Usage shown
- **WHEN** a user who owns 2 custom domains on a plan allowing 3 views their plan
- **THEN** custom domains show 2 of 3 used

#### Scenario: Over limit shown
- **WHEN** a user owns more resources than their limit allows
- **THEN** usage shows the count over the limit and how many are suspended

#### Scenario: Route usage
- **WHEN** a user with 40 routes across the workspaces they own, on a plan allowing 50, views their plan
- **THEN** routes show 40 of 50 used

#### Scenario: Click usage
- **WHEN** a user's routes received 7,200 clicks since the start of the current month (UTC), on a plan allowing 10,000, and the user views their plan
- **THEN** monthly clicks show 7,200 of 10,000 used, with the date the count resets

### Requirement: Dashboard reflects entitlements
The dashboard SHALL show a feature or action that the applicable entitlements do not allow as locked, with a hint that an upgrade is needed, and SHALL NOT let the user start it. Workspace features SHALL follow the current workspace's Owner. Actions on the user's own resources SHALL follow the user's own entitlements. The API SHALL remain the only enforcement.

#### Scenario: Conversions locked
- **WHEN** a member opens a workspace whose Owner lacks `conversions`
- **THEN** Conversions is shown locked with an upgrade hint and no conversion can be created from the dashboard

#### Scenario: Limit reached
- **WHEN** a user's custom domain usage equals their limit
- **THEN** the add-domain action is shown locked with an upgrade hint

#### Scenario: Switching workspace
- **WHEN** a user switches to a workspace whose Owner has `conversions`
- **THEN** Conversions is unlocked without reloading the page

#### Scenario: Stale entitlements
- **WHEN** the dashboard allows an action that the API refuses with upgrade required
- **THEN** the dashboard shows the upgrade hint and reloads the entitlements

#### Scenario: Route limit reached
- **WHEN** a member opens a workspace whose Owner's route usage equals their `routes` limit
- **THEN** the create-route and import actions are shown locked with an upgrade hint

#### Scenario: Analytics locked
- **WHEN** a member opens analytics in a workspace whose Owner is over their `monthly_clicks` limit
- **THEN** the analytics views show an upgrade hint, the click usage, and the reset date instead of charts

### Requirement: Plan keys are fixed
A plan's key SHALL NOT change after the plan is created. A request to change it SHALL be refused and nothing SHALL be stored.

#### Scenario: Rename a key
- **WHEN** an admin saves the plan `pro` with the key `professional`
- **THEN** the request is refused, the message says that the key cannot be changed, and the plan is unchanged

#### Scenario: Rename a plan
- **WHEN** an admin saves the plan `pro` with the name "Professional" and the same key
- **THEN** the new name is stored

### Requirement: Outdated plan edits are refused
When an edit says which version of the plan it was based on, and the plan has changed since, the system SHALL refuse the edit as a conflict and store nothing.

#### Scenario: Two administrators edit a plan
- **GIVEN** two administrators who opened the same plan
- **WHEN** the first saves a new `routes` limit and the second then saves a new name
- **THEN** the second save is refused and the first one's `routes` limit stays

#### Scenario: Unchanged since it was opened
- **WHEN** an administrator saves a plan nobody else changed
- **THEN** the edit is stored

### Requirement: Impact of a plan edit
For a set of new values, a system admin SHALL be able to see, without storing anything, how many users on the plan are affected, how many resources of each kind would be suspended and restored, how many routes would stop and start redirecting, and how many users would lose or gain each feature. The result SHALL match what saving those values does if nothing else changes in between.

#### Scenario: Lower a limit
- **GIVEN** 120 users on Free, of whom 14 own more than 20 routes
- **WHEN** an admin asks for the impact of lowering `routes` from 50 to 20
- **THEN** 14 users are affected, and the routes beyond the oldest 20 of each are counted as suspended

#### Scenario: Covered by a grant
- **GIVEN** a user with 40 routes and a `routes` grant of 500
- **WHEN** an admin asks for the impact of lowering their plan's `routes` to 20
- **THEN** that user is not counted as affected

#### Scenario: Routes on a suspended domain
- **GIVEN** a user within their `routes` limit with 30 redirecting routes on their newest custom domain
- **WHEN** an admin asks for the impact of a `custom_domains` limit that suspends that domain
- **THEN** 1 domain is counted as suspended and 30 routes as stopping

#### Scenario: Route already stopped
- **GIVEN** a route that an administrator blocked
- **WHEN** an edit would also suspend it by plan
- **THEN** it is counted as suspended but not as stopping

#### Scenario: Raise a limit
- **GIVEN** a user with 10 routes suspended by plan
- **WHEN** an admin asks for the impact of a `routes` limit that covers them all
- **THEN** the 10 routes are counted as restored

#### Scenario: Invalid value
- **WHEN** an admin asks for the impact of a count on a flag key
- **THEN** the request is refused and the key is named, as for a save

### Requirement: Seeded plans
A new installation SHALL start with the plans Free, Pro and Agency. Free SHALL be the default and have no price. Pro SHALL cost 9 EUR per month and Agency 49 EUR per month.

#### Scenario: Free
- **WHEN** a new installation is set up
- **THEN** Free allows 50 routes, 10,000 monthly clicks, 1 custom domain, 1 workspace and 2 workspace members, with `conversions`, `mcp` and `api` off

#### Scenario: Pro
- **WHEN** a new installation is set up
- **THEN** Pro allows 1,000 routes, 100,000 monthly clicks, 3 custom domains, 3 workspaces and 10 workspace members, with `conversions`, `mcp` and `api` on

#### Scenario: Agency
- **WHEN** a new installation is set up
- **THEN** Agency allows 10,000 routes, 1,000,000 monthly clicks, 50 custom domains, 50 workspaces and 50 workspace members, with `conversions`, `mcp` and `api` on

### Requirement: Updated seed values keep an administrator's changes
When an update changes a seeded plan, the system SHALL replace only values that still equal the earlier seed. The new limits SHALL then apply to users already on the plan, as after a plan edit.

#### Scenario: Unchanged plan
- **GIVEN** an installation whose Pro plan has the earlier 5,000 routes
- **WHEN** it is updated
- **THEN** Pro allows 1,000 routes, and routes above that are suspended for users on Pro

#### Scenario: Value set by an administrator
- **GIVEN** an administrator who set Pro's `custom_domains` to 25
- **WHEN** the installation is updated
- **THEN** Pro still allows 25 custom domains

#### Scenario: Plan key already used
- **GIVEN** an administrator who created a plan with the key `agency`
- **WHEN** the installation is updated
- **THEN** that plan is unchanged
