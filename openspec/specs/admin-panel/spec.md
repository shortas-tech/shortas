# admin-panel Specification

## Purpose

Gives system administrators one place to see the general state of the service (users, plans, routes and their status) and to act on users and routes, separate from the customer dashboard.

## Requirements

### Requirement: Administrator-only access
The admin panel SHALL be a separate web app from the dashboard and SHALL be usable only by system administrators: users with the Keycloak realm role `admin`, or members of the Cognito group `admin`, depending on the environment's identity provider. Every admin API endpoint SHALL refuse other callers with forbidden. Being an Owner or Admin of a workspace SHALL NOT grant access.

#### Scenario: Administrator signs in
- **WHEN** a system administrator signs in to the admin panel
- **THEN** the overview is shown

#### Scenario: Ordinary user signs in
- **WHEN** a user who is not a system administrator signs in to the admin panel
- **THEN** the panel shows that access is restricted to administrators and loads no data

#### Scenario: Workspace admin calls the admin API
- **WHEN** a user who is Admin of a workspace but not a system administrator requests the admin users list
- **THEN** the request is refused with forbidden

#### Scenario: Admin panel on AWS
- **GIVEN** an environment on AWS, configured for Cognito
- **WHEN** a member of the Cognito group `admin` opens the admin panel's address
- **THEN** they sign in through Cognito and the overview is shown

### Requirement: Overview figures
The overview SHALL show the number of users in total, per plan and blocked; the number of workspaces and domains; and the number of routes in total and by status: active, blocked by a safety check, blocked by an administrator, and suspended by plan. It SHALL show how many routes wait in the review queue and link to it. The numbers of workspaces and domains SHALL link to their lists. Variants SHALL NOT be counted as separate routes. Figures SHALL be current to within one minute.

#### Scenario: Users per plan
- **GIVEN** 120 users on Free and 15 on Pro
- **WHEN** an administrator opens the overview
- **THEN** it shows 135 users, 120 on Free and 15 on Pro

#### Scenario: Route statuses
- **GIVEN** 1000 routes, of which 4 are blocked by a safety check, 2 by an administrator and 30 are suspended by plan
- **WHEN** an administrator opens the overview
- **THEN** it shows those counts and 964 active routes

#### Scenario: A route with several blocks
- **GIVEN** a route that is both blocked by a safety check and blocked by an administrator
- **WHEN** an administrator opens the overview
- **THEN** the route is counted once, as blocked by an administrator

#### Scenario: Routes waiting for review
- **GIVEN** 4 routes blocked by a safety check, of which 3 wait for a decision
- **WHEN** an administrator opens the overview
- **THEN** it shows 4 routes blocked by a safety check and 3 waiting for review, with a link to the review queue

#### Scenario: Open the domains
- **WHEN** an administrator selects the number of domains on the overview
- **THEN** the domains list is shown

### Requirement: Users list
The admin panel SHALL list all users with their email, name, plan, grants, sign-up date, number of owned workspaces, number of routes in those workspaces and blocked state. The list SHALL be searchable by email or name, filterable by plan and by blocked state, and paginated.

#### Scenario: Search by email
- **WHEN** an administrator searches for `acme.com`
- **THEN** only users whose email or name contains `acme.com` are listed

#### Scenario: Filter blocked users
- **WHEN** an administrator filters the list to blocked users
- **THEN** only blocked users are listed, each with the block reason and date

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

### Requirement: Routes list across workspaces
The admin panel SHALL list routes from all workspaces with their short URL, main destination, status, block reason, workspace, owner and creation date. The list SHALL be filterable by status (active, blocked by safety check, blocked by administrator, suspended by plan), by owner, by workspace, by domain and to routes with an approval, searchable by short URL or destination, and paginated. A route stopped only because its Owner is blocked SHALL be shown differently from a route an administrator blocked.

#### Scenario: Blocked routes only
- **WHEN** an administrator filters the routes list to routes blocked by a safety check
- **THEN** only those routes are listed, each with its threat type

#### Scenario: Routes of one user
- **WHEN** an administrator opens the routes list from a user's page
- **THEN** the list shows only routes in workspaces that user owns

#### Scenario: Paste a short URL
- **GIVEN** a route `spring` on the domain `go.acme.com`
- **WHEN** an administrator searches for `https://go.acme.com/Spring?utm_source=mail`
- **THEN** that route is listed

#### Scenario: Search by destination
- **WHEN** an administrator searches for `https://shop.example/sale?id=7`
- **THEN** the routes whose main destination contains that text are listed

#### Scenario: Filter by domain
- **WHEN** an administrator filters the routes list by the domain `go.acme.com`
- **THEN** only routes on that domain are listed

#### Scenario: Owner is blocked
- **GIVEN** a route that no administrator blocked, in a workspace whose Owner is blocked
- **WHEN** an administrator views it in the routes list
- **THEN** it is shown as stopped because its Owner is blocked, and it is still included when filtering by blocked by administrator

#### Scenario: Allowed routes
- **GIVEN** a route an administrator allowed although its destination is on the threat list
- **WHEN** an administrator filters the routes list to allowed routes
- **THEN** that route is listed

#### Scenario: Routes of one workspace
- **WHEN** an administrator opens the routes list from a workspace's page
- **THEN** only that workspace's routes are listed, the workspace is named, and the filter can be removed

### Requirement: Administrator actions require a reason
Blocking or unblocking a user or a route from the admin panel, and keeping a route blocked or allowing it, SHALL require the administrator to enter a reason, and the panel SHALL ask for confirmation before applying it.

#### Scenario: No reason given
- **WHEN** an administrator tries to block a route without entering a reason
- **THEN** the block is not applied and the panel asks for a reason

#### Scenario: Allow without a reason
- **WHEN** an administrator tries to allow a route without entering a reason
- **THEN** the route stays blocked and the panel asks for a reason

### Requirement: Plan and grant changes are confirmed
Before changing a user's plan, or setting or removing a grant, the admin panel SHALL ask for confirmation and show each effective value that will change, before and after. Nothing SHALL be stored until the administrator confirms. A reason SHALL NOT be required.

#### Scenario: Change a plan
- **GIVEN** a user on Pro with 1000 routes and no grants
- **WHEN** an administrator picks Free, which allows 50 routes
- **THEN** the panel shows `routes` going from 1000 to 50 and changes nothing until it is confirmed

#### Scenario: Cancel
- **WHEN** an administrator picks another plan and cancels
- **THEN** the user's plan is unchanged and the panel shows the current plan as selected

#### Scenario: A grant outweighs the plan
- **GIVEN** a user with a `routes` grant of 500
- **WHEN** an administrator picks a plan with a different `routes` value
- **THEN** `routes` is not shown as changing

#### Scenario: Remove a grant
- **GIVEN** a user whose plan allows 50 routes and who has a `routes` grant of 500
- **WHEN** an administrator chooses to remove that grant
- **THEN** the panel shows `routes` going from 500 to 50 and removes the grant only once confirmed

#### Scenario: Plan managed by billing
- **GIVEN** a user whose plan is set by a subscription
- **WHEN** an administrator picks another plan
- **THEN** the confirmation says that the next subscription event replaces it

### Requirement: Impact of blocking a user
The confirmation for blocking a user SHALL state how many routes and how many owned workspaces the block affects.

#### Scenario: Block an owner
- **GIVEN** a user who owns 2 workspaces with 40 routes in total
- **WHEN** an administrator starts blocking that user
- **THEN** the confirmation says that 40 routes in 2 workspaces will stop redirecting

### Requirement: Unblock is offered for every block it can lift
A route's page SHALL offer Unblock whenever the route has an administrator's block or a safety block, whatever else stops it. The confirmation SHALL say which blocks will be lifted and what will still stop the route. Unblock SHALL NOT be offered when the route has neither block. When the route has a safety block the action SHALL be called Allow, and its confirmation SHALL list the flagged addresses and threats it approves.

#### Scenario: Safety block under a plan suspension
- **GIVEN** a route blocked by a safety check and suspended by plan
- **WHEN** an administrator starts unblocking it
- **THEN** the confirmation says the safety block will be lifted and the route will stay suspended by plan

#### Scenario: Route of a blocked Owner
- **GIVEN** a route an administrator blocked, whose Owner is also blocked
- **WHEN** an administrator starts unblocking it
- **THEN** the confirmation says the route stays stopped until its Owner is unblocked

#### Scenario: Only the Owner is blocked
- **GIVEN** a route with no block of its own, whose Owner is blocked
- **WHEN** an administrator opens it
- **THEN** no Unblock is offered, and the page links to the Owner

#### Scenario: Allow a flagged destination
- **GIVEN** a route blocked because `https://shop.example/a` is flagged as malware
- **WHEN** an administrator starts allowing it
- **THEN** the confirmation says that `https://shop.example/a` is approved for this route although it is flagged as malware

#### Scenario: Nothing known about the threat
- **GIVEN** a safety block from before flagged addresses were recorded, not checked since
- **WHEN** an administrator starts allowing it
- **THEN** the confirmation says that the next check may block the route again

### Requirement: Tables are paged
Every table in the admin panel whose number of rows can grow SHALL be shown one page at a time, with controls for the next and previous page and the range of rows shown. The controls SHALL be hidden when all rows fit on one page. Changing a filter or search SHALL return to the first page. Tables with a fixed set of rows SHALL NOT be paged.

#### Scenario: Next and previous
- **GIVEN** 120 users and 50 users per page
- **WHEN** an administrator goes to the next page of the users list and then back
- **THEN** rows 51 to 100 replace the first 50, and going back shows rows 1 to 50 again

#### Scenario: Last page
- **WHEN** an administrator reaches the last page of a table
- **THEN** no further page is offered

#### Scenario: Filter from a later page
- **GIVEN** an administrator on the third page of the routes list
- **WHEN** they change the status filter
- **THEN** the first page of the filtered routes is shown

#### Scenario: Return from a detail page
- **GIVEN** an administrator who opened a user from the second page of the users list
- **WHEN** they go back in the browser
- **THEN** the second page is shown again

#### Scenario: Many owned workspaces
- **GIVEN** a user who owns 25 workspaces
- **WHEN** an administrator opens that user
- **THEN** the owned workspaces are shown one page at a time

### Requirement: Lists are readable on a phone
On a phone-sized screen, the users, domains, workspaces, workspace members, invitations, plans, routes, review queue, audit and entitlements tables SHALL show every value of a row without scrolling sideways, each value with its label.

#### Scenario: Routes on a phone
- **WHEN** an administrator opens the routes list on a screen 390 px wide
- **THEN** each route shows its short URL, destination, status, workspace, owner and creation date within the width of the screen

### Requirement: Review queue
The admin panel SHALL list the routes whose safety block waits for an administrator's decision, longest waiting first and paged, each with its short URL, flagged addresses, threats, Owner and waiting time. Routes that an administrator blocked, or whose Owner is blocked, SHALL NOT be listed while that block stands.

#### Scenario: New safety block
- **WHEN** a safety check blocks a route
- **THEN** the route appears at the end of the review queue

#### Scenario: Block the Owner
- **GIVEN** 5 routes of one Owner in the review queue
- **WHEN** an administrator blocks that Owner
- **THEN** the 5 routes leave the queue, and return if the Owner is unblocked

#### Scenario: Suspended by plan
- **GIVEN** a route that is blocked by a safety check and suspended by plan
- **WHEN** an administrator opens the queue
- **THEN** the route is listed and shown as also suspended by plan

#### Scenario: Nothing to review
- **WHEN** an administrator opens the queue and no route waits
- **THEN** the page says that nothing needs review

### Requirement: Evidence for a safety block
For a route with a safety block or an approval, the review queue and the route's page SHALL show each flagged address with its threat type, since when the route is flagged and when it was last checked. Flagged addresses SHALL be shown as text that can't be opened by clicking it.

#### Scenario: Conditional destination flagged
- **GIVEN** a route with a safe main destination and a condition whose destination is flagged
- **WHEN** an administrator reviews the route
- **THEN** the condition's destination is shown as the flagged address

#### Scenario: Destination has become safe
- **GIVEN** a blocked route whose last check found no threat
- **WHEN** an administrator reviews the route
- **THEN** it is shown as no longer flagged, with the time of that check and what was flagged before

### Requirement: Keep a route blocked
An administrator SHALL be able to decide that a safety block stays. The route SHALL leave the review queue and stay blocked. It SHALL return to the queue when a check finds an address or threat the decision didn't cover, or when a check no longer finds any threat.

#### Scenario: Same threat found again
- **GIVEN** a route an administrator kept blocked
- **WHEN** the next check finds the same threat at the same address
- **THEN** the route stays out of the queue

#### Scenario: Destination becomes safe
- **GIVEN** a route an administrator kept blocked
- **WHEN** a check finds no threat any more
- **THEN** the route stays blocked and returns to the queue, shown as no longer flagged

#### Scenario: Owner points the link elsewhere
- **GIVEN** a route an administrator kept blocked
- **WHEN** its owner changes the destination to another flagged address
- **THEN** the route returns to the queue with the new address

### Requirement: Decisions apply to what was reviewed
A decision SHALL cover only the flagged addresses and threats the administrator was shown. If they have changed since, the decision SHALL be refused and the current ones shown.

#### Scenario: New threat while deciding
- **GIVEN** an administrator reviewing a route flagged for one address
- **WHEN** a check flags a second address before the administrator allows the route
- **THEN** nothing is stored, the route stays blocked, and the panel shows both addresses

#### Scenario: Another administrator was faster
- **GIVEN** two administrators reviewing the same route
- **WHEN** the second decides after the first has allowed it
- **THEN** the second decision is refused and the panel shows the route as allowed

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

### Requirement: Domains list
The admin panel SHALL list all domains, newest first, with their name, owner, DNS status, whether they are suspended by plan, number of routes and creation date. The list SHALL be searchable by domain name or owner email, and filterable by DNS status, by plan suspension and by owner. Variants SHALL NOT be counted as separate routes.

#### Scenario: Failed domains
- **WHEN** an administrator filters the list to domains whose DNS check failed
- **THEN** only those domains are listed, each with the reason

#### Scenario: Search by owner
- **WHEN** an administrator searches for `acme.com`
- **THEN** domains whose name or whose owner's email contains `acme.com` are listed

#### Scenario: Domains of one user
- **WHEN** an administrator opens the domains list from a user's page
- **THEN** only domains that user owns are listed

### Requirement: Domain page
A domain's page SHALL show its DNS status, certificate, plan suspension and owner separately, so that each possible cause of a problem can be told apart. It SHALL link to the owner and to the domain's routes. It SHALL NOT offer any change to the domain.

#### Scenario: Suspended domain with correct DNS
- **GIVEN** a domain that passes its DNS check and is suspended by plan
- **WHEN** an administrator opens it
- **THEN** the page shows DNS as verified and the domain as suspended by plan

#### Scenario: Blocked owner
- **GIVEN** a domain whose owner is blocked
- **WHEN** an administrator opens it
- **THEN** the page shows that the owner is blocked and links to them

#### Scenario: Unknown domain
- **WHEN** an administrator opens a domain that doesn't exist
- **THEN** the page says that it was not found

### Requirement: DNS status of a domain
The panel SHALL show the result of a domain's last DNS check with its reason in words, when it was checked and when the next check is due. It SHALL use the same words for a reason as the customer dashboard. For a failed check it SHALL say that links may still redirect. A next check that is overdue or unknown SHALL be shown as such.

#### Scenario: Wrong TXT record
- **GIVEN** a domain whose last check failed with reason `txt_record_mismatch`
- **WHEN** an administrator opens it
- **THEN** the page shows "DNS check failed" and "TXT record value incorrect", with the times of the last and next check

#### Scenario: Resolver error
- **GIVEN** a domain whose last check failed with reason `dns_error: SERVFAIL`
- **WHEN** an administrator opens it
- **THEN** the page shows a DNS error with the text `SERVFAIL`

#### Scenario: Checks have stopped
- **GIVEN** a domain whose next check was due an hour ago
- **WHEN** an administrator opens it
- **THEN** the page shows the check as overdue

### Requirement: Shared domains are not shown as verified
The panel SHALL mark a shared domain as shared, with DNS not checked, and SHALL NOT present it as verified. Shared domains SHALL be a separate choice in the DNS status filter, and SHALL be shown without an owner and without DNS records to set.

#### Scenario: Shared domain in the list
- **GIVEN** `shortas.space` is a shared domain
- **WHEN** an administrator opens the domains list
- **THEN** it is marked "Shared, DNS not checked"

#### Scenario: Filter by verified
- **WHEN** an administrator filters the list to verified domains
- **THEN** no shared domain is listed

### Requirement: Certificate of a domain
A domain's page SHALL show whether the router has a certificate for it: valid with its expiry date, expired with that date, or none. When this cannot be read within a few seconds, the page SHALL show the certificate as unknown and everything else as usual.

#### Scenario: Valid certificate
- **WHEN** an administrator opens a domain whose certificate expires on 1 March 2027
- **THEN** the page shows it as valid until that date

#### Scenario: No certificate
- **WHEN** an administrator opens a domain for which the router has no certificate
- **THEN** the page shows that there is none and that visitors get a browser warning over HTTPS

#### Scenario: Router does not answer
- **WHEN** the certificate cannot be read
- **THEN** the page shows it as unknown, not as missing, and shows the rest of the domain

### Requirement: DNS records a domain needs
A custom domain's page SHALL list the TXT record, the target name if there is one, and the addresses the domain needs, the same values the owner sees in the dashboard. When the service's DNS settings cannot be read, the page SHALL say so and show everything else as usual.

#### Scenario: Custom domain
- **WHEN** an administrator opens the custom domain `go.example.com`
- **THEN** the page lists the TXT record `_shortas-domain-challenge.go.example.com` with the domain's challenge value, and the allowed addresses

#### Scenario: Target name set
- **WHEN** a target name is set and an administrator opens a custom domain
- **THEN** the page also lists the target name for a CNAME record

#### Scenario: DNS settings unavailable
- **WHEN** the DNS settings cannot be read
- **THEN** the page says that the records can't be shown now and shows the domain's status as usual

### Requirement: Workspaces list
The admin panel SHALL list all workspaces, newest first, with their name, type, owner, number of members, number of routes, whether they are suspended by plan, and creation date. The list SHALL be searchable by workspace name or owner email, and filterable by plan suspension and by owner. A workspace without an owner SHALL be listed as such.

#### Scenario: Search by name
- **WHEN** an administrator searches for `marketing`
- **THEN** workspaces whose name or whose owner's email contains `marketing` are listed

#### Scenario: Suspended workspaces
- **WHEN** an administrator filters the list to workspaces suspended by plan
- **THEN** only those are listed

### Requirement: Workspace page
A workspace's page SHALL show its owner, plan suspension and number of routes, and its members with email, role, joining date and whether their membership is suspended by plan. It SHALL link to its members' pages and to its routes. It SHALL NOT offer any change to the workspace.

#### Scenario: Suspended member
- **GIVEN** a workspace with a member suspended by plan
- **WHEN** an administrator opens it
- **THEN** that member is listed and marked as suspended by plan

#### Scenario: Many members
- **GIVEN** a workspace with 300 members
- **WHEN** an administrator opens it
- **THEN** the members are shown one page at a time

### Requirement: Pending invitations of a workspace
A workspace's page SHALL list its pending invitations with the invited email, role, sender and expiry. Invitations past their expiry SHALL NOT be listed as pending. The admin API SHALL NOT return an invitation's token or anything derived from it.

#### Scenario: Pending invitation
- **GIVEN** `ana@example.com` was invited as Member and has not answered
- **WHEN** an administrator opens the workspace
- **THEN** the invitation is listed with its email, role and expiry, and without a link to accept it

#### Scenario: Invitation just expired
- **GIVEN** an invitation whose expiry has passed but which is not marked expired yet
- **WHEN** an administrator opens the workspace
- **THEN** it is not listed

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

### Requirement: Links from users and routes
A user's page SHALL link to each workspace they own and to their domains. A route's page SHALL link to its workspace and to its domain.

#### Scenario: From a route to its domain
- **WHEN** an administrator opens a route on `go.acme.com` and selects the domain
- **THEN** the page of `go.acme.com` is shown
