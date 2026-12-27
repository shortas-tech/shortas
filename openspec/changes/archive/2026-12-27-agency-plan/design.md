# Design

## Context

See proposal.md for the reasons and the limits.

- Plans and their values are rows in the database, and `[billing.polar.products]` links plan keys to Polar products. A third plan needs no new structure.
- `BillingService::start_checkout` refuses anyone whose subscription gives access, and `PlanBilling.tsx` hides every upgrade from them. That was right with one paid plan.
- `sync_user` already sets the plan from whatever product the current subscription has. A changed product therefore reaches the plan through the existing webhook.
- `purchasable` comes from a `BTreeMap`, so it is in alphabetical order: Agency before Pro.
- Polar's customer portal lets customers change plan, which is on by default. How a change is billed follows the organization's proration setting. See [what customers can do](https://polar.sh/docs/features/subscriptions/manage) and [proration](https://polar.sh/docs/features/subscriptions/proration).

## Goals / Non-Goals

**Goals:**

- A subscriber can move between Pro and Agency without a second subscription.
- Nobody is charged without confirming the amount first.

**Non-Goals:**

- Calculating or showing prorated amounts in Shortas.
- Showing a planned downgrade in the dashboard. The portal shows it.

## Decisions

### 1. Plan changes happen in Polar's portal

"Upgrade to Agency" opens the existing portal session for a subscriber, and a checkout for everyone else. The customer confirms the change there, and the webhook moves them.

*Alternative:* call Polar's `PATCH /v1/subscriptions/{id}` from our API. Rejected: it charges the saved card at once, so we would have to build a price preview, a confirmation and handling for failed payments, all of which the portal has.

*Alternative:* allow a second checkout. Rejected: the user would pay for two subscriptions.

### 2. Upgrades are charged now, downgrades wait

The Polar organization uses "Prorate upgrades, schedule downgrades". An upgrade is charged for the rest of the month and applies at once. A downgrade applies at the next renewal, so nothing is suspended in a month already paid for.

This is a setting in Polar's dashboard, so the deployment guide has to name it. The API version Shortas uses, `2026-10`, can't pass this option itself.

### 3. Order by price, decided by the API

`purchasable` is returned with the cheapest plan first. The dashboard offers the plans after the user's own, or all of them if the user's plan isn't in the list (Free, or a plan an admin made). The shape of the response stays the same.

### 4. New values through a migration

A new migration adds Agency and changes Pro. Applied migrations can't be edited.

- Pro's values change only where they still equal the old seeded value, so an administrator's own values are kept.
- If a plan with the key `agency` already exists, it stays as it is.
- Lower limits need a reconcile, which saving a plan in the admin panel queues for its users. The migration queues the same for users on Pro whose values changed.

### 5. Back to the plan card

The portal session gets a `return_url` that leads to the plan card. The dashboard then syncs once, as after a checkout, so the new plan shows even if the webhook is late. It doesn't poll for a change: the user may have only looked at an invoice.

### 6. Pro stays "most popular"

Most visitors are single teams, and only one option can be marked. The agencies section leads agencies to their plan.

## Risks / Trade-offs

- [Polar settings are made by hand and can be wrong] → The deployment guide lists them, and the sandbox test covers upgrade and downgrade.
- [A subscription that is set to end can't change plan] → The customer first undoes the cancellation in the same portal.
- [After a planned downgrade the plan card still says "Agency renews on" the date] → Accepted for now. The portal shows the planned change.
- [AWS services fail to start when a named secret value is missing] → Add the value to the secret before applying the Terraform change. An empty value is allowed and leaves Agency unsold.
- [The limits are a first guess] → They are plan values, so an administrator can raise them without a release. The landing page and guide must then be changed too.

## Migration Plan

1. In Polar, create the Agency product at 49 EUR per month with public visibility, and choose the proration setting. Keep plan changes on in the portal.
2. Set the Agency product ID in the deployment.
3. Deploy the API and `billing-sync`, then the dashboard, then the landing page and guide.

To roll back, remove the Agency product ID, which stops sales, and deploy the earlier landing page. The plan can stay in the database. Do this only while nobody subscribes to Agency: a subscription to an unlinked product no longer changes the user's plan.
