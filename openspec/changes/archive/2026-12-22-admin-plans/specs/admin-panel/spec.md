# Spec Delta

## ADDED Requirements

### Requirement: Plans list
The admin panel SHALL list all plans with their name, key, price and number of users, and SHALL mark the default plan and plans linked to a payment product. The number of users SHALL link to the users on that plan.

#### Scenario: Plans with users
- **GIVEN** 120 users on Free and 15 on Pro
- **WHEN** an administrator opens the plans list
- **THEN** Free shows 120 users and is marked as the default, and Pro shows 15

### Requirement: Create and edit a plan
An administrator SHALL be able to create a plan, and to change an existing plan's name, price and value for each entitlement key. The same validation as the admin plans API SHALL apply. The key SHALL be entered only when creating a plan. A plan's page SHALL show every audit entry about that plan.

#### Scenario: Create a plan
- **WHEN** an administrator creates the plan `team` with 500 routes and unlimited clicks
- **THEN** the plan is listed with no users, and an audit entry records it

#### Scenario: Key already used
- **WHEN** an administrator creates a plan with the key of an existing plan
- **THEN** nothing is stored and the panel says that the key is taken

#### Scenario: Price of a paid plan
- **WHEN** an administrator edits a plan linked to a payment product
- **THEN** the panel says that the price shown here changes neither what is charged nor the landing page

### Requirement: Plan edits are confirmed with their impact
Before storing an edit to a plan, the admin panel SHALL ask for confirmation and show each changed value before and after. When an entitlement value changes, it SHALL also show the impact of the edit, and SHALL NOT allow confirming until the impact is shown. A reason SHALL NOT be required.

#### Scenario: Lower a limit
- **GIVEN** a plan with 120 users
- **WHEN** an administrator lowers `routes` so that 14 users have 230 routes too many
- **THEN** the confirmation says that 14 of 120 users are affected and 230 routes stop redirecting, and nothing changes until it is confirmed

#### Scenario: Only the name changes
- **WHEN** an administrator changes only a plan's name
- **THEN** the confirmation shows the old and new name and says that no user is affected

#### Scenario: Lower the click limit
- **WHEN** an administrator lowers `monthly_clicks`
- **THEN** the confirmation says that users over the new limit lose analytics but no links, and that their number is not known

#### Scenario: Impact unavailable
- **WHEN** the impact cannot be worked out
- **THEN** the panel says so, offers to try again, and stores nothing

#### Scenario: Plan changed meanwhile
- **GIVEN** an administrator editing a plan
- **WHEN** another administrator saves the same plan first
- **THEN** the later save is refused, and the panel says that nothing was saved and shows the current plan

### Requirement: Make a plan the default
Making a plan the default SHALL be an action of its own with a confirmation. The confirmation SHALL say that new users and users whose subscription ends get this plan, and that users keep the plan they are on.

#### Scenario: Change the default
- **GIVEN** Free is the default plan
- **WHEN** an administrator makes Starter the default and confirms
- **THEN** Starter is marked as the default, Free no longer is, and users on Free stay on it

### Requirement: Delete a plan from the panel
An administrator SHALL be able to delete a plan after a confirmation. Deleting SHALL NOT be offered for the default plan, a plan with users or a plan linked to a payment product, and the panel SHALL say which of these applies.

#### Scenario: Unused plan
- **WHEN** an administrator deletes a plan nobody is on and confirms
- **THEN** the plan is gone from the list and an audit entry records it

#### Scenario: Plan with users
- **WHEN** an administrator opens a plan with 15 users
- **THEN** deleting is not offered and the page says that 15 users are on the plan

## MODIFIED Requirements

### Requirement: Plan and extra features from the panel
From a user's page an administrator SHALL be able to change the user's plan and to add, change or remove a grant for any entitlement key. The page SHALL show the user's effective value for each key and whether it comes from the plan or a grant, and for each limit counted per user, how much is used and how much is suspended by plan. The same validation as the admin plans API SHALL apply.

#### Scenario: Grant an extra feature
- **GIVEN** a Free user without `conversions`
- **WHEN** an administrator grants `conversions` to that user
- **THEN** the user can use conversions on their next request and the page shows `conversions` as granted

#### Scenario: Remove a grant
- **WHEN** an administrator removes a user's `routes` grant
- **THEN** the user's `routes` limit returns to their plan's value

#### Scenario: Invalid grant
- **WHEN** an administrator sets a count on the flag key `mcp`
- **THEN** the change is refused, the key is named and nothing is stored

#### Scenario: Usage against a limit
- **GIVEN** a user who owns 60 routes on a plan allowing 50
- **WHEN** an administrator opens that user
- **THEN** `routes` shows 60 of 50 used, with 10 suspended

#### Scenario: Click count unavailable
- **WHEN** the user's click count cannot be read
- **THEN** the page shows the click usage as unknown and everything else as usual

### Requirement: Lists are readable on a phone
On a phone-sized screen, the users, plans, routes, review queue, audit and entitlements tables SHALL show every value of a row without scrolling sideways, each value with its label.

#### Scenario: Routes on a phone
- **WHEN** an administrator opens the routes list on a screen 390 px wide
- **THEN** each route shows its short URL, destination, status, workspace, owner and creation date within the width of the screen
