# Spec Delta

## ADDED Requirements

### Requirement: Revenue per route across conversions
Members of a workspace SHALL be able to request, for a period, each route's clicks, conversions, net revenue per currency and revenue per click across all of the workspace's conversions except drafts, plus the conversions and net revenue not credited to any route. Conversions and net revenue SHALL be counted on the day of the conversion.

#### Scenario: Two conversions
- **GIVEN** a route with 3 sign-ups without a value and 2 purchases of 49 EUR each
- **WHEN** a member requests revenue per route
- **THEN** the route has 5 conversions and 98 EUR

#### Scenario: Refund
- **GIVEN** a 49 EUR purchase credited to a route on 3 March and refunded in full on 10 April
- **WHEN** a member requests March
- **THEN** the purchase adds 0 EUR to the route

#### Scenario: Adds up
- **WHEN** a member requests revenue per route and the workspace's totals for the same period
- **THEN** the conversions and net revenue of all routes and of the uncredited part equal the totals, in every currency

### Requirement: Choosing the routes of the request
The request for revenue per route SHALL accept an order (net revenue in one currency, clicks, conversions or revenue per click) with a limit of at most 100, considered over all of the workspace's routes. Instead of an order it SHALL accept up to 100 named routes, all of which SHALL be in the workspace.

#### Scenario: Top routes by revenue
- **WHEN** a member requests the first 10 routes by net revenue in EUR
- **THEN** the answer has the 10 routes with the most EUR, whatever their clicks

#### Scenario: Route of another workspace
- **WHEN** one of the named routes is not in the workspace
- **THEN** the request is refused, and nothing about that route is disclosed

### Requirement: Revenue per day across conversions
Members of a workspace SHALL be able to request conversions and net revenue per currency for each day of a period, across all of its conversions except drafts, for the whole workspace or for one of its routes. A day without conversions SHALL be included as zero.

#### Scenario: Workspace
- **WHEN** a member requests 30 days
- **THEN** the answer has 30 days, and their sum equals the workspace's totals for that period

### Requirement: Access to figures across conversions
Requests for figures across conversions SHALL follow the rules of a single conversion's statistics: members only, and refused while analytics are paused because the Owner is over their monthly clicks.

#### Scenario: Non-member
- **WHEN** a user outside the workspace requests revenue per route
- **THEN** the request is refused

#### Scenario: Analytics paused
- **WHEN** a member requests it while analytics are paused
- **THEN** it is refused for the same reason as the workspace's other statistics

### Requirement: Funnel on route analytics
Route analytics SHALL show the funnel of an active conversion that covers the route, counting only that route's clicks, when the route had trackable clicks in the period. When several conversions cover the route, a choice SHALL be offered, starting with the one with the most conversions.

#### Scenario: Purchase funnel
- **GIVEN** a route with 2,840 trackable clicks, 398 of which reached the cart and 114 a purchase
- **WHEN** a member opens its analytics
- **THEN** the funnel shows 2,840, 398 and 114

#### Scenario: Route not covered
- **WHEN** no active conversion covers the route
- **THEN** no funnel is shown

## MODIFIED Requirements

### Requirement: Dashboard tile
The main dashboard SHALL show conversions for the current workspace and period. When the workspace has conversions defined, its key figures SHALL include Conversions and, in the chosen currency, Net revenue. A Conversions card listing the top conversions SHALL be shown only when there were conversions in the period. When the workspace has no conversions defined, neither figure SHALL be shown, and the invitation of the link ranking applies.

#### Scenario: No conversions defined
- **WHEN** the workspace has none and the member can manage conversions
- **THEN** the invitation is shown, and no Conversions card or figure is shown

#### Scenario: No conversions defined, read-only member
- **WHEN** the workspace has none and the member cannot manage conversions
- **THEN** no Conversions card or figure is shown

#### Scenario: Conversions defined but none in the period
- **WHEN** the workspace has conversions defined but none occurred in the period
- **THEN** Conversions shows 0 and no Conversions card is shown
