# Tasks

## 1. Plans in the API

- [x] 1.1 Add a migration that creates Agency and lowers Pro's values where they still equal the old seed (design decision 4). Verify with database tests for a new installation, an unchanged Pro, a Pro value set by an administrator, and an existing plan with the key `agency`.
- [x] 1.2 In the same migration, queue a reconcile for users on Pro if its values changed. Verify with a test that a Pro user with more than 1,000 routes has the newest ones suspended after the outbox is processed.
- [x] 1.3 Name Pro and Agency in the MCP refusal, and mention Agency in the comment on `EntitlementKey`. Verify that the MCP tests pass with the new text.

## 2. Billing in the API

- [x] 2.1 Return `purchasable` with the cheapest plan first. Verify with a unit test that has Pro and Agency linked, and one with only Pro.
- [x] 2.2 Pass a `return_url` to the portal session that leads to the plan card. Verify with the Polar client's request test.
- [x] 2.3 Test that a subscription whose product changes from Pro to Agency moves the user, and that a second checkout is still refused.
- [x] 2.4 Describe plan changes, the return address and the Agency product in `api/README.md` and the example config files. Verify that the API starts with the documented settings.

## 3. Dashboard

- [x] 3.1 Offer upgrades as in spec `billing`, "Upgrades offered": checkout without a subscription, portal with one, none while a payment is past due. Verify with component tests for each scenario.
- [x] 3.2 Sync the plan once when the user returns from the portal. Verify with a component test that the new plan shows and that nothing polls.
- [x] 3.3 Check the upgrade intent for Agency, for a new visitor and for a Pro subscriber. Verify with tests.
- [x] 3.4 Name both plans on the AI assistants page and update example values in the dashboard and admin tests. Verify that both test suites pass.
- [x] 3.5 Check the plan card on Free, Pro and Agency at 360px and 1440px, light and dark. Verify with screenshots.

## 4. Landing page

- [x] 4.1 Add Agency to pricing with "Get Agency", update Pro's limits, and lay out four options. Verify with tests, and with screenshots at 360px, 768px and 1440px without sideways scrolling.
- [x] 4.2 Update the agencies section, the hero, the "How it works" text and the "Included in Pro" labels. Verify with tests that no text still names Pro as the only paid plan.
- [x] 4.3 Update the FAQ on cancelling, changing plan, invited people and payment. Verify with the FAQ tests.

## 5. Customer guide

- [x] 5.1 Update the plans page: the three plans, and how to upgrade, downgrade and cancel. Verify each number against the migration.
- [x] 5.2 Update the pages on conversion tracking and AI assistants where they name Pro, and retake the plan card screenshot. Verify that the guide builds and the docs check finds no problems.

## 6. Deployment

- [x] 6.1 Pass `POLAR_AGENCY_PRODUCT_ID` to the API and `billing-sync` in the local and both Hetzner setups, and add it to their example files. Verify with `docker compose config` with and without a value.
- [x] 6.2 Add the Agency product to the AWS Polar secret and its README. Verify with `terraform validate`; nothing is deployed.
- [x] 6.3 Describe the Polar settings in `docs/operate/deployment.md`: public product, plan changes on, proration setting. Verify the names against Polar's documentation.

## 7. Check in the Polar sandbox

- [x] 7.1 With an Agency product in the sandbox, buy Pro with a test card, upgrade to Agency, and check the charge, the single subscription and the new limits.
- [x] 7.2 Downgrade to Pro and check that Agency stays until the renewal. Try an upgrade with a card that is declined and check that Pro stays.

## Workflow follow-up

- Before release, create the production product and settings in Polar as in the design's migration plan.
- Archive the change after release.
