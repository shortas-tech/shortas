# Proposal

## Why

The click router takes a click's client address from the last `X-Forwarded-For` entry and never checks who added it. Where the router faces the internet directly (Hetzner, the local stack), anyone can set the header and choose the address, and so the country, that is stored for their click. That skews country stats, unique visitor counts, and every geo-based routing rule. On AWS the opposite problem exists for conversions: no trusted proxies are configured, so the per-address rate limit sees only the load balancer's address and puts every client in one bucket.

## What Changes

- Clicks take their client address with the rule the conversion endpoints already use. A forwarded address is believed only when it was added by a configured trusted proxy. Otherwise the connection's address is used.
- One `trusted_proxies` setting serves both clicks and conversions. It moves out of the `[conversions]` section. **BREAKING** (config only): `conversions.trusted_proxies` is no longer read. No deployment sets it today.
- AWS configs list the VPC range (`10.1.0.0/16`) as trusted, because the public ALB sits in front of the router there. Hetzner and local configs keep the list empty, because clients connect to the router directly.
- Unchanged: the debug address override (`x_debug_ip`) still works only on routes whose owner allowed debugging.

## Capabilities

### New Capabilities
- `client-address`: how the router decides which address a request came from, for clicks (stored address, country, geo rules) and for conversion rate limits, and which proxies it believes.

### Modified Capabilities
None. `conversion-ingestion`'s "Forged forwarding header" scenario already describes the behavior conversions keep.

## Impact

- `redirect/click-router`:
  - Client address detection for clicks (`core/ip.rs`, `core/flow_router.rs`), built on `core/client_address.rs`.
  - Settings (`settings.rs`, `config/*.toml`).
  - Conversion endpoints' wiring of the setting.
- Deployments:
  - AWS router configs gain the trusted VPC range.
  - Hetzner and local configs are unchanged.
- Data: only new clicks are affected. Clicks recorded before this change keep their stored address and country.
