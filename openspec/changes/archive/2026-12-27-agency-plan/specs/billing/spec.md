# Spec Delta

## ADDED Requirements

### Requirement: Change between paid plans
A user whose subscription gives access SHALL be able to move it to another purchasable plan in Polar's customer portal, opened from the plan card. The user SHALL see the price and confirm it there before anything is charged. A plan change SHALL NOT create a second subscription.

#### Scenario: Upgrade to Agency
- **WHEN** a Pro subscriber chooses "Upgrade to Agency" and confirms in the portal
- **THEN** their existing subscription is for Agency, and Agency's entitlements apply once Polar confirms it

#### Scenario: Not confirmed
- **WHEN** a Pro subscriber opens the portal and leaves without confirming
- **THEN** they stay on Pro and nothing is charged

#### Scenario: Payment fails
- **WHEN** the payment for an upgrade fails
- **THEN** the subscription and the plan stay as they were

#### Scenario: Return from the portal
- **WHEN** a user returns to the dashboard after changing the plan
- **THEN** the plan card shows the new plan

### Requirement: Downgrades wait for the renewal
On the hosted service, a change to a cheaper plan SHALL apply when the current paid period ends. Until then the user SHALL keep the plan they paid for.

#### Scenario: Agency to Pro
- **WHEN** an Agency subscriber changes to Pro in the middle of a paid month
- **THEN** they stay on Agency until the renewal, and then move to Pro, with resources over its limits suspended as for any plan change

### Requirement: Upgrades offered
The plan card SHALL offer the purchasable plans that cost more than the user's own, the cheapest first. A user on a plan that cannot be bought SHALL be offered every purchasable plan.

#### Scenario: Free user
- **WHEN** a Free user views their plan
- **THEN** they are offered Pro and then Agency, each leading to a checkout

#### Scenario: Pro subscriber
- **WHEN** a Pro subscriber views their plan
- **THEN** they are offered only Agency, leading to the customer portal

#### Scenario: Agency subscriber
- **WHEN** an Agency subscriber views their plan
- **THEN** no upgrade is offered, and they can still manage their billing

#### Scenario: Agency not linked
- **WHEN** the deployment links only Pro to a product
- **THEN** Agency is offered to nobody

#### Scenario: Payment past due
- **WHEN** a subscriber whose renewal payment failed views their plan
- **THEN** they are asked to update the payment method and no upgrade is offered

## MODIFIED Requirements

### Requirement: Upgrade intent survives sign-in
The dashboard SHALL accept an upgrade intent naming a plan. When a visitor arrives with that intent, the dashboard SHALL have them sign in or sign up first and then start checkout for that plan without further clicks. A user whose subscription already gives access SHALL be shown their plan card instead.

#### Scenario: New visitor
- **WHEN** a visitor opens the dashboard with an upgrade intent for Pro and is not signed in
- **THEN** they are asked to sign in or sign up, and afterwards they are sent to the Pro checkout

#### Scenario: New visitor for Agency
- **WHEN** a visitor opens the dashboard with an upgrade intent for Agency and is not signed in
- **THEN** they are asked to sign in or sign up, and afterwards they are sent to the Agency checkout

#### Scenario: Already on Pro
- **WHEN** a user whose subscription already gives Pro opens the dashboard with an upgrade intent for Pro
- **THEN** no checkout starts and the plan card shows their current subscription

#### Scenario: Pro subscriber wants Agency
- **WHEN** a Pro subscriber opens the dashboard with an upgrade intent for Agency
- **THEN** no checkout starts and the plan card offers the upgrade to Agency

#### Scenario: Billing disabled
- **WHEN** a visitor opens the dashboard with an upgrade intent on a deployment without billing
- **THEN** the intent is ignored and the dashboard opens normally
