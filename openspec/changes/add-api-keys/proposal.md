# Proposal

## Why

Customers' own programs can't use Shortas: the API accepts only the tokens of signed-in users, which expire within minutes. The guide's API page says so and sends developers to the generated reference, which also lists requests that only our staff can make.

## What Changes

- **API keys:** a person creates keys for one workspace in the dashboard. A key is read-only, or reads and writes, and never does more than that person's role allows. Keys can expire, be rotated with a 24-hour overlap, and be revoked.
- **Public API:** a small API of its own at `/public/v1`, the only place where keys work. It creates, reads, changes and deletes links, and reads statistics, conversions, domains and the workspace. Its format is separate from the dashboard's, so the dashboard can change without breaking customers' programs. The key decides the workspace, and nothing outside it can be reached.
- **Plans:** a new entitlement, `api`, on for Pro and Agency. The plan of the workspace's Owner counts.
- **Own allowance:** requests with keys no longer compete with the dashboard for the same 300 requests a minute.
- **Guide:** the API page becomes a section with its own reference and examples. It replaces the link to Swagger, and with it the decision in `rebuild-documentation` that Swagger is the reference for customers.
- **Pricing:** the landing page, the plan card and the guide say which plans include API access.

Out of scope:
- Keys owned by a workspace instead of a person.
- Keys for the MCP server, which keeps its own sign-in.
- Client libraries, webhooks and choosing single permissions per key.
- Raw click data, changing conversions, and editing or deleting links in bulk. They can be added later without breaking anyone.
- Closing `/swagger-ui` to the public, which is a separate change.

## Capabilities

### New Capabilities

- `api-keys`: creating, listing, rotating, expiring and revoking keys, who may do it, and when a key stops working.
- `public-api`: the requests customers' programs can make, how they stay in the key's workspace, their format, errors and allowance.

### Modified Capabilities

- `plan-entitlements`: the `api` flag and its value in the seeded plans.
- `customer-guide`: the guide documents the API itself, without the generated reference.
- `landing-pricing`: the options show whether API access is included.

## Impact

- **API:** new routes under `/public/v1` with their own sign-in, a table for keys, and endpoints to manage them. The dashboard's endpoints and their sign-in stay as they are.
- **MCP server:** its code for links, rules, bulk creation and statistics moves to where the public API can use it too. The tools behave as before.
- **Dashboard:** a new page, API keys, and a row on the plan card.
- **Admin panel:** `api` in plans, grants and the preview of a plan edit.
- **Guide and landing page:** new pages, plan table, pricing.
- **CI:** a check that the guide and the list of public requests agree.
- **Compatibility:** the documented requests become a promise to customers. Changing them later can break their programs.
