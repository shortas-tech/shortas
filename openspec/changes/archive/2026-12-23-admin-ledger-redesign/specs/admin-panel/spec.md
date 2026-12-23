# Spec Delta

## ADDED Requirements

### Requirement: The review queue leads the overview
The overview SHALL show the number of routes waiting for review above all other figures, with a link to the queue. When no route waits it SHALL say that nothing needs review.

#### Scenario: Routes wait
- **GIVEN** 3 routes wait for a decision
- **WHEN** an administrator opens the overview
- **THEN** "3 routes waiting for review" is the first thing below the page header and links to the queue

#### Scenario: Nothing waits
- **GIVEN** no route waits for a decision
- **WHEN** an administrator opens the overview
- **THEN** the same place says that nothing needs review

### Requirement: Blocking does not lead a user's page
On a user's page, Block user SHALL come after the plan and the owned workspaces and SHALL NOT be drawn as the page's primary action. A user who is blocked SHALL be shown as blocked at the top of the page, with who blocked them, when, why, and Unblock.

#### Scenario: User who is not blocked
- **WHEN** an administrator opens the page of a user who is not blocked
- **THEN** the plan comes first, and Block user is offered below the owned workspaces

#### Scenario: Blocked user
- **GIVEN** a user blocked for "Spam campaign"
- **WHEN** an administrator opens their page
- **THEN** the block, its reason and Unblock are shown directly below the page header

### Requirement: Lists fit the page
At every screen width from 360px, the tables of the admin panel SHALL show all their columns or labelled values without scrolling sideways and without cutting a value off at the edge of the page. Text that is shortened SHALL be readable in full.

#### Scenario: Routes on a laptop
- **WHEN** an administrator opens the routes list on a screen 1440px wide
- **THEN** short link, destination, status, workspace, owner and creation date are all visible

#### Scenario: Routes on a tablet
- **WHEN** an administrator opens the routes list on a screen 768px wide
- **THEN** every value of a route is visible and the page does not scroll sideways

#### Scenario: Shortened destination
- **GIVEN** a destination too long for its column
- **WHEN** an administrator opens that route's page
- **THEN** the whole destination is shown
