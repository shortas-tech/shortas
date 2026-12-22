# Spec Delta

## ADDED Requirements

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
A custom domain's page SHALL list the TXT record and the addresses the domain needs, the same values the owner sees in the dashboard. When the service's DNS settings cannot be read, the page SHALL say so and show everything else as usual.

#### Scenario: Custom domain
- **WHEN** an administrator opens the custom domain `go.example.com`
- **THEN** the page lists the TXT record `_shortas-domain-challenge.go.example.com` with the domain's challenge value, and the allowed addresses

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

### Requirement: Links to workspaces and domains
A user's page SHALL link to each workspace they own and to their domains. A route's page SHALL link to its workspace and to its domain.

#### Scenario: From a route to its domain
- **WHEN** an administrator opens a route on `go.acme.com` and selects the domain
- **THEN** the page of `go.acme.com` is shown

#### Scenario: Route without a workspace
- **WHEN** an administrator opens a route that belongs to no workspace
- **THEN** no workspace link is shown

## MODIFIED Requirements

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

### Requirement: Lists are readable on a phone
On a phone-sized screen, the users, domains, workspaces, workspace members, invitations, plans, routes, review queue, audit and entitlements tables SHALL show every value of a row without scrolling sideways, each value with its label.

#### Scenario: Routes on a phone
- **WHEN** an administrator opens the routes list on a screen 390 px wide
- **THEN** each route shows its short URL, destination, status, workspace, owner and creation date within the width of the screen
