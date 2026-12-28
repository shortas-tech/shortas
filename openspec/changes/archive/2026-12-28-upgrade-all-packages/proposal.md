# Proposal

## Why

Many packages are far behind their latest versions, and three web apps are built with `react-scripts`, whose latest release still allows only TypeScript 3 and 4 and brings in most of their roughly 40 audit findings each. Shortas has no live customers yet, so this is the cheapest time for the breaking updates.

## What Changes

- **Rust compiler:** 1.95 to 1.101 in the 13 Dockerfiles, or 1.100 if the 1.101 image is still missing. A `rust-toolchain.toml` pins the same version for local work and CI.
- **Rust packages:** the 33 compatible updates in both workspaces, and the 28 breaking ones, except where a package is removed instead.
- **Unused packages:** `tokio-graceful-shutdown`, `env_logger`, `typed-builder`, `signal-hook` and `async-recursion` are removed from the Rust manifests, and `date-fns` and `react-bootstrap` from the dashboard, after confirming that nothing uses them.
- **CI actions:** updated to their latest major versions.
- **Web build:** Vite and Vitest replace `react-scripts` and Jest in the landing page, admin panel and dashboard. Node moves to 26 in all four web images and in CI.
- **Web packages:** TypeScript 7, React 19, React Router 7, Recharts 3, React Simple Maps 5, Lucide 1, Testing Library and the remaining outdated packages, including the two fonts of the customer guide.

Users should see no difference. Public addresses, API paths, setting names and stored data stay the same.

### Out of scope

- Servers in the Compose files and Terraform, such as PostgreSQL, Elasticsearch, MongoDB and Grafana, and the versions of Terraform and its providers. These get their own change.
- Base images other than Rust and Node.
- Rust edition 2024.
- The `elasticsearch` crate: it has only alpha releases, and the servers are Elasticsearch 7.17 and OpenSearch 2.19.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement changes, so `.openspec.yaml` sets `skip_specs: true`. The existing specs are what the updated apps are checked against.

## Impact

- **Rust:** both `Cargo.toml` workspaces and lock files, all services and workers. The most code changes are expected around `sqlx` (295 query calls) and `lapin` (11 files).
- **Web apps:** build and test setup, 89 test files, `Dockerfile`, `index.html`, `tsconfig.json` and the reading of build-time settings.
- **CI and docs:** the workflows in `.github/workflows`, and `docs/develop/contributing.md`.
- **Security alerts:** closes the `protobuf` and probably the `maxminddb` alert, the `react-router` alerts, and those that come from `react-scripts`. The alerts of the customer guide stay open until its packages publish a fix. The `rsa` alert is checked again after the `sqlx` update.
