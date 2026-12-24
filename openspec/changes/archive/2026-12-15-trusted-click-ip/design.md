# Design

## Context

- **Clicks:** `core/ip.rs` (`IPExtractor`) sets each click's `client_ip`.
  - On routes with `allow_debug`, a debug override (`x_debug_ip`) wins.
  - Otherwise the last `X-Forwarded-For` entry is used as it is.
  - Only without that header does it fall back to the connection address (`remote_addr`).
  - `client_ip` feeds the stored hit, country detection (`load_country`) and therefore geo rules.
- **Conversions:** the endpoints use `core/client_address.rs` (`TrustedProxies::client_address`). It walks `X-Forwarded-For` from the right, only while the current address is in the configured networks. The networks are read from `conversions.trusted_proxies`, which is empty in every config.
- **Deployments:**
  - **AWS:** every environment sends router traffic through a public ALB inside the VPC `10.1.0.0/16`. Prod loads `config/aws.toml`; dev and budget load `config/aws-dev.toml`. The ALB appends the real client address to `X-Forwarded-For`.
  - **Hetzner (`infra/hetzner*`) and the local stack:** the router's ports are published directly by Docker, which keeps the client's source address.

## Goals / Non-Goals

**Goals:**
- One function decides the client address for clicks and conversions.
- Each deployment's config states which proxies are in front of it.

**Non-Goals:**
- Changing the debug override, which remains a route owner's opt-in.
- `Forwarded` (RFC 7239) or PROXY protocol support. No deployment uses them.
- Rewriting addresses of clicks already stored.

## Decisions

**D1. Clicks reuse `TrustedProxies`.**
- `IPExtractor` holds a `TrustedProxies` and, outside debug, returns `proxies.client_address(remote_addr, headers)`.
- If `remote_addr` is missing (tests, unusual adapters), it returns `None`, as it does today without a header. It does not believe the header.
- Alternative considered: a second parser in `ip.rs`. Rejected, because two rules would drift apart, which is the bug being fixed.

**D2. One top-level setting.**
- `trusted_proxies` becomes a top-level `[network]` section (`network.trusted_proxies`, env `APP__NETWORK__TRUSTED_PROXIES`).
- `app.rs` parses it once at startup and fails on an invalid entry, as conversions do now. The single parsed value goes to both the `FlowRouter` and the conversion endpoints.
- `conversions.trusted_proxies` is removed. Nothing sets it, so there is no fallback to read.
- Alternative considered: keep it under `[conversions]` and read it for clicks. Rejected, because clicks work with conversions disabled.

**D3. Deployment values.**
- `aws.toml` and `aws-dev.toml` set `["10.1.0.0/16"]`: the ALB's nodes live in the VPC, and clients never connect from inside it.
- `default.toml`, `development.toml` and `production.toml` (Hetzner) keep `[]`.

**D4. Canonical addresses.** IPv4-mapped IPv6 peers are reduced to IPv4 (already done by `client_address`), so `::ffff:10.1.0.5` matches `10.1.0.0/16` and stored addresses stay IPv4.

## Risks / Trade-offs

- **AWS deploys before its config value:** clicks would record the ALB's address, so every country would come out unknown. → Mitigation: ship the config with the code, and add a check in the AWS deploy verification that a click's stored country isn't empty.
- **A future proxy in front of Hetzner** (Caddy, Cloudflare) would make every click look like the proxy until it is listed. → Mitigation: a comment beside the setting in each config, and a note in the infra README.
- **The VPC range covers internal callers too:** a compromised in-VPC service could forge addresses. That's acceptable, because those services are already trusted with more.

## Migration Plan

1. Merge the code and config changes together. Each router reads its own environment's config, so there's no ordering between services.
2. Deploy. New clicks get trustworthy addresses; old clicks are untouched.
3. Rollback: redeploy the previous image. Its config keys are ignored by the new layout, and vice versa.
