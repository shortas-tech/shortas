# Tasks

## 1. One trusted-proxy setting

- [x] 1.1 Add a `[network]` section with `trusted_proxies` to `redirect/click-router/src/settings.rs` (default empty), and remove `conversions.trusted_proxies`. Verify: a settings test that loads `APP__NETWORK__TRUSTED_PROXIES` and the default.
- [x] 1.2 Parse it once in `app.rs` with `TrustedProxies::parse`, fail startup on an invalid entry, and pass the parsed value to the conversion endpoints instead of their own parse. Verify: the existing `conversion_endpoints_tests` forged-header tests pass unchanged.
- [x] 1.3 Update the configs: `[network] trusted_proxies = []` with an explanatory comment in `default.toml`, and `["10.1.0.0/16"]` in `aws.toml` and `aws-dev.toml`. Remove the old key from `[conversions]`. Verify: `cargo test` settings tests load each run mode, and `grep -rn trusted_proxies redirect/click-router/config` shows only `[network]` entries.

## 2. Clicks use the trusted-proxy rule

- [x] 2.1 Make `IPExtractor` hold `TrustedProxies` and, outside debug, return `client_address(remote_addr, headers)`, or `None` without a connection address. Pass the setting into `FlowRouter` (constructor or `with_trusted_proxies`, like `with_click_ids`). Verify: unit tests in `core/ip.rs` for the spec scenarios (forged header without trust, trusted load balancer, trusted chain, no trust configured, IPv4-mapped peer).
- [x] 2.2 Keep the debug override limited to routes with `allow_debug`. Verify: a `flow_router_tests` case where a route without debugging gets an `x_debug_ip` and the address stays the connection's.
- [x] 2.3 Add a flow test where a direct client sends a forged `X-Forwarded-For`. Verify: the registered hit carries the connection address, and a country rule for the forged country does not match.
- [x] 2.4 Run the click-router test suite. Verify: `cargo test -p click-router` passes.

## 3. Documentation

- [x] 3.1 Note in `infra/hetzner/README.md` and `infra/hetzner-budget/README.md` that a proxy placed in front of the router must be added to `APP__NETWORK__TRUSTED_PROXIES`. Verify: the README section exists.

## 4. Local-stack check

- [x] 4.1 Rebuild the router on the local stack and send clicks with a forged `X-Forwarded-For`. Verify: `click_stream` stores the real connection address and country for them. Then start the router with `APP__NETWORK__TRUSTED_PROXIES` set to the Docker network range and check that the forwarded address is used.
