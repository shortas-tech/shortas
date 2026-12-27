# Proposal

## Why

Agencies are the first customers Shortas wants to win, but no plan is made for them. Pro includes 10 workspaces and 10 domains for 9 EUR, so an agency with 10 clients pays the same as a single team, and one with more clients can only contact sales.

## What Changes

- Add an **Agency** plan at 49 EUR per month, bought in the dashboard like Pro.
- **BREAKING**: reduce what Pro includes. There are no paying customers yet, so nobody needs to be moved over.

| | Free | Pro | Agency |
|---|---|---|---|
| Price per month | 0 EUR | 9 EUR | 49 EUR |
| Links | 50 | 1,000 (was 5,000) | 10,000 |
| Clicks per month | 10,000 | 100,000 (was 500,000) | 1,000,000 |
| Own domains | 1 | 3 (was 10) | 50 |
| Workspaces, besides the personal one | 1 | 3 (was 10) | 50 |
| Members per workspace | 2 | 10 (was 20) | 50 |
| Conversion tracking, AI assistants | no | yes | yes |

- Let a Pro subscriber move to Agency, and back. Today a subscriber is offered no other plan.
- Offer only plans above the user's own as upgrades, the cheapest first.
- Show Agency on the landing page and in the customer guide, and stop naming Pro as the only paid plan.

Not included: yearly billing, prices per client or per seat, and AI assistants for everyone an agency invites. Each person still needs a paid plan of their own to connect one.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `plan-entitlements`: the plans a new installation starts with, and their limits.
- `billing`: moving between paid plans, and which upgrades are offered.
- `landing-pricing`: four options, the new limits, and a way to buy Agency.
- `landing-page`: the agencies section names the Agency plan, features are marked with every plan that has them, and the FAQ covers changing plans.
- `mcp-server`: the refusal names both plans that include AI assistants.

## Impact

- **API**: a migration for the plans, the order of purchasable plans, the return address of the billing portal, and the MCP refusal text.
- **Dashboard**: the plan card, the upgrade intent and the AI assistants page.
- **Landing page and customer guide**: pricing, agencies, FAQ, "Included in Pro" labels, and the plans page.
- **Deployment**: a new setting for the Agency product in the local, Hetzner and AWS setups.
- **Polar**: an Agency product and two settings, made by hand in the sandbox and in production.
