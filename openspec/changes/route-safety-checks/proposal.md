# Proposal

## Why

Unsafe links can stay live on Shortas without anyone noticing. When a Safe Browsing lookup fails, or the threat lists are missing, the link counts as safe for 24 hours; conditional destinations are never checked; and a route is dropped from checking for good if the verifier is unreachable for a few seconds. The first live deployment hit the last one: no route on it was checked until its configuration was fixed by hand.

## What Changes

- Before each round of checks, the route verifier confirms that Safe Browsing flags a known test URL. If it doesn't, no route is marked as safe, an error is logged, and the next round tries again.
- A lookup that fails is retried within minutes. It no longer counts as safe for 24 hours.
- Every web destination of a route is checked: the main one and each conditional one. Changing any of them triggers a new check.
- Registering a route for checks, or removing it, is retried until the verifier accepts it.
- Routes that already exist are registered again once, so links created before this change get checked too.
- The Safe Browsing container keeps its threat lists when it is recreated, and its health check reports its real state, in the Hetzner, Hetzner budget and local setups.
- Out of scope:
  - Holding new links back until their first check. They still work at once and are checked soon after.
  - Re-checking a route when someone unblocks it.
  - Replacing `gglsbl-rest`. Google's free Safe Browsing API is for non-commercial use only and version 4 is deprecated, so a move to Web Risk is needed **before Shortas takes real payments**. That is a separate change.
  - Running Safe Browsing on AWS, where it isn't deployed today.

## Capabilities

### New Capabilities
- `route-safety`: checking route destinations against a threat list and blocking unsafe routes. Covers which destinations are checked and when, what happens when a check can't be completed, and how routes are registered for checks.

### Modified Capabilities

None. `plan-enforcement` and `mcp-server` mention safety blocks, but what they require stays the same.

## Impact

- **Route verifier** (`workers/route-verifier`): Safe Browsing client, verification worker, the verify endpoint, settings and README.
- **API** (`api/`): collecting destinations and queueing checks in `route_service.rs`, the outbox message and its processing, and one migration that queues existing routes.
- **Deployment**: the `safe-browsing` service in `infra/hetzner-budget`, `infra/hetzner` and `redirect/docker-compose.yml`. The first start after the update downloads the threat lists again.
- **Operations**: a deployment with a missing or invalid `GSB_API_KEY`, which today looks healthy, will log an error every round and check nothing.
- **Dependency**: needs the API to know the verifier's address (`APP__ROUTE_VERIFIER__BASE_URL`), added to both Hetzner setups in pull request #4.
