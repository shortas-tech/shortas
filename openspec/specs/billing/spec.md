# billing Specification

## Purpose

Lets users pay for a plan through Polar, keeps each user's plan in step with their Polar subscription, and leaves billing off for deployments that do not configure it.

## Requirements

### Requirement: Billing is off unless configured
Billing SHALL be enabled only when Polar is configured at deploy time. While it is disabled, the system SHALL offer no checkout, customer portal or webhook endpoint, the dashboard SHALL show no billing controls, and plans SHALL be assigned only by admins.

#### Scenario: Self-hosted deployment
- **WHEN** Shortas is deployed without Polar configuration
- **THEN** the plan card shows no upgrade or manage-billing action and the billing endpoints respond with not found

#### Scenario: Hosted deployment
- **WHEN** Shortas is deployed with Polar configured
- **THEN** a user on the Free plan sees an action to upgrade to Pro

### Requirement: Paid plans are linked to Polar products
The deploy configuration SHALL link plan keys to Polar products. Only a plan with a linked product SHALL be purchasable. A product without a linked plan SHALL NOT change any user's plan.

#### Scenario: Pro is purchasable
- **WHEN** the configuration links plan key `pro` to a Polar product
- **THEN** users can start a checkout for Pro

#### Scenario: Unlinked plan
- **WHEN** a user asks to check out a plan with no linked product
- **THEN** the request is rejected and no checkout is created

#### Scenario: Unknown product in a subscription
- **WHEN** Polar reports a subscription to a product that no plan is linked to
- **THEN** the user's plan is not changed and the event is logged

### Requirement: Checkout
A signed-in user SHALL be able to start a Polar checkout for a purchasable plan. The checkout SHALL be tied to that user, and on completion the user SHALL return to the dashboard.

#### Scenario: Start checkout
- **WHEN** a Free user chooses to upgrade to Pro
- **THEN** they are sent to a Polar checkout for Pro tied to their account

#### Scenario: Already subscribed
- **WHEN** a user whose subscription currently gives access tries to start another checkout
- **THEN** the request is refused and the user is directed to manage their existing subscription

#### Scenario: Return after payment
- **WHEN** a user completes the checkout
- **THEN** they return to the dashboard, which shows their plan as Pro once Polar confirms the subscription

#### Scenario: Abandoned checkout
- **WHEN** a user leaves the checkout without paying
- **THEN** their plan does not change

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

### Requirement: Subscription sets the plan
While a user's subscription gives access, the user SHALL be on the plan linked to its product. A subscription gives access while it is active, while it is cancelled but its paid period has not ended, and while a renewal payment is past due and Polar is still retrying. When the subscription stops giving access, the user SHALL move to the default plan.

#### Scenario: Subscription starts
- **WHEN** Polar reports that a user's Pro subscription is active
- **THEN** the user is on Pro and Pro's entitlements apply on their next request

#### Scenario: Cancelled before period end
- **WHEN** a user cancels and the paid period has not ended
- **THEN** the user stays on Pro until the period ends

#### Scenario: Payment past due
- **WHEN** a renewal payment fails and Polar is retrying it
- **THEN** the user stays on Pro

#### Scenario: Access revoked
- **WHEN** Polar revokes the subscription, at the end of a cancelled period or after payment retries fail
- **THEN** the user moves to the default plan and resources over its limits are suspended as for any plan change

### Requirement: Subscription takes precedence over admin assignment
A change in a user's subscription SHALL set the user's plan even if an admin assigned a different plan. A plan an admin assigns to a user with no subscription SHALL NOT be changed by billing. Grants SHALL keep replacing plan values whatever set the plan.

#### Scenario: Admin assignment overwritten
- **WHEN** an admin moves a subscribed Pro user to Free and Polar then reports a change to that subscription
- **THEN** the user is on Pro again

#### Scenario: Admin assignment without a subscription
- **WHEN** an admin moves a user with no subscription to Pro
- **THEN** the user stays on Pro and billing does not change it

#### Scenario: Grant kept
- **WHEN** a user with a `custom_domains` grant of 50 subscribes to Pro
- **THEN** the user may own 50 custom domains

### Requirement: Webhook authenticity
The system SHALL accept Polar webhook deliveries only when their signature is valid for the configured secret, and SHALL reject all others without changing any state.

#### Scenario: Valid delivery
- **WHEN** a correctly signed subscription event arrives
- **THEN** it is accepted and processed

#### Scenario: Forged delivery
- **WHEN** a delivery arrives with a missing or invalid signature
- **THEN** it is rejected and no plan or subscription changes

### Requirement: Webhook processing is idempotent and order-independent
Processing a subscription event SHALL bring the user's stored subscription and plan to the subscription's current state in Polar. Receiving the same event again, or receiving events out of order, SHALL leave the same result.

#### Scenario: Duplicate delivery
- **WHEN** the same event is delivered twice
- **THEN** the user's plan and subscription are the same as after the first delivery

#### Scenario: Out-of-order delivery
- **WHEN** a revocation event is processed and an older activation event for the same subscription arrives afterwards
- **THEN** the user stays on the default plan

#### Scenario: Temporary failure
- **WHEN** processing fails because Polar or the database is unavailable
- **THEN** the delivery is answered with an error so that Polar retries it

### Requirement: Subscription status visible
The plan card SHALL show, for a user with a subscription, its plan, whether it renews or ends, and the date of the next renewal or end. A past-due subscription SHALL be shown with a prompt to update the payment method.

#### Scenario: Renewing
- **WHEN** a Pro subscriber with an active subscription views their plan
- **THEN** the card shows Pro and the date it renews

#### Scenario: Ending
- **WHEN** a subscriber who cancelled views their plan before the period ends
- **THEN** the card shows Pro and the date it ends

#### Scenario: Past due
- **WHEN** a subscriber whose renewal payment failed views their plan
- **THEN** the card shows that payment is past due with an action to update the payment method

### Requirement: Customer portal
A user who has a Polar customer record SHALL be able to open Polar's customer portal from the plan card, where they can cancel, change their payment method and see invoices. Users without one SHALL not see the action.

#### Scenario: Manage billing
- **WHEN** a subscriber chooses to manage billing
- **THEN** they are sent to Polar's customer portal for their own customer record

#### Scenario: Never subscribed
- **WHEN** a Free user who never subscribed views their plan
- **THEN** no manage-billing action is shown

### Requirement: Only the user pays for their own plan
Checkout and the customer portal SHALL act only for the signed-in user. Workspace members SHALL NOT be offered checkout or the portal for a workspace Owner's plan.

#### Scenario: Member in an Owner's workspace
- **WHEN** a member views a workspace whose Owner lacks `conversions`
- **THEN** the upgrade hint does not offer them a checkout for the Owner's plan

### Requirement: Linked plans cannot be deleted
While billing is configured, a plan linked to a payment product SHALL NOT be deleted, even when no user is on it.

#### Scenario: Delete a linked plan
- **GIVEN** plan `pro` linked to a Polar product, with no users on it
- **WHEN** a system admin tries to delete it
- **THEN** the deletion is refused and the message says that the plan is linked to a payment product

#### Scenario: Billing not configured
- **GIVEN** a deployment without billing, and a plan that is not the default and has no users
- **WHEN** a system admin deletes it
- **THEN** the plan is deleted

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
