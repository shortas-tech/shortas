# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- There are two Cargo workspaces with separate lock files. `redirect/shortas-common` belongs to the root workspace but is used by both, so its dependencies must work in both.
- Rust is tested on GitHub only after a merge to `main`, and the three web apps are not tested there at all. A pull request therefore relies on local runs.
- 176 Rust tests are ignored by default because they need PostgreSQL, DynamoDB, Kinesis, ClickHouse or other services. They cover much of what the breaking updates touch.
- `infra/aws/scripts/publish-site.sh` treats files under `static/` as hashed and permanent. Terraform routes `/static/*`, and nginx in the admin panel caches `/static/`.
- The web apps read settings at runtime from `env.js` under `REACT_APP_*` names, which Compose, Terraform and the entrypoints also use.

## Goals / Non-Goals

**Goals:**
- Each pull request can be reviewed, tested and reverted alone.
- Deployment files and scripts need no change because of the new web build.

**Non-Goals:**
- Refactoring beyond what an update requires.
- Adding pull request test jobs for Rust or the web apps.

## Decisions

### One pull request per task group

The groups in tasks.md follow the order below, each on its own branch from `main`. A single large pull request would make it hard to tell which package caused a regression.

1. Compiler, so that new warnings are not mixed with package changes
2. Compatible updates, unused packages and CI actions
3. Breaking Rust updates, in groups by what they talk to
4. Vite, Vitest and Node: landing first (18 test files), then admin (10), then dashboard (61)
5. TypeScript, React and the remaining web packages

Landing goes first because it is already on React 19 and has no API calls or sign-in, so it proves the setup.

### Pin Rust in `rust-toolchain.toml` and in the Dockerfiles

The toolchain file at the repository root covers both workspaces and CI. The Dockerfiles keep `RUST_VERSION`, because the image tag is chosen before any file is read. If a Dockerfile copies the toolchain file into the build and the versions differ, `rustup` downloads a second compiler, so both must change together.

On 2026-12-27 Rust 1.101.0 was released but `rust:1.101-slim-trixie` was not on Docker Hub, while the 1.100 image was. Use 1.101 if its image exists when the work starts, otherwise 1.100 everywhere. Using 1.101 only locally would bring back the difference that the pin removes.

### Keep both workspaces on the same versions

A package used by both workspaces is updated in both within the same pull request. Today they have drifted, for example `tokio` 1.54 and 1.53.

### Mark dynamic SQL as safe only after checking it

`sqlx` 0.9 is expected to refuse SQL built at runtime unless it is explicitly marked as safe. For each such query, confirm that only constants and fixed fragments are inserted and that values are bound, then mark it. A helper that marks everything would defeat the check.

### Vite instead of another build tool

Vite and Vitest share one configuration, and Vitest's mocking API is close to Jest's, which matters with about 90 `jest.mock` calls. Staying on `react-scripts` blocks TypeScript 5 and later. Next.js or another framework would change how the apps are hosted.

Keep these parts of the current build:

| Part | Setting |
|---|---|
| Output folder `build` | `build.outDir` |
| Hashed files under `static/` | `build.assetsDir` |
| `REACT_APP_*` names | `envPrefix`, read through `import.meta.env` |
| `env.js` loaded before the app | a plain script tag in `index.html`, not bundled |
| Ports, and the dashboard's proxy to port 8080 | `server` |
| Supported browsers | `build.target`, from the current `browserslist` |

`runtimeEnv.ts` reads `process.env[key]` with a variable key. It must read from `import.meta.env` instead, because `process` does not exist in a Vite browser build.

### Keep linting and type checks

`react-scripts build` also runs ESLint and the type check, while Vite does neither. The `build` script becomes a type check followed by `vite build`. A `lint` script keeps the React Hooks rules, using ESLint directly.

### Node 26 everywhere

Vitest needs Node 22.12 or later, and Node 20 is past end of life. Version 26 is also what is installed locally. The images use `npm ci`, so they install exactly what the lock file says; the dashboard and admin images use `npm install` today.

### Changes to the plan made during the work

- **TLS library.** `rustls` marks its `ring` provider as deprecated. Everything now uses `aws_lc_rs`, its default, starting in group 2.
- **More unused packages.** `derive_more`, `validator` and `reqwest` in Click Router API were not used and are removed instead of updated. The same goes for the `web-vitals` package in the dashboard and `user-event` in the admin panel and landing page.
- **New tests with fixed values.** Webhook signatures, domain challenges, invitation hashes and conversion secrets had none. Their expected values come from OpenSSL, and they passed with the old packages first.
- **TypeScript 7 and `jest-dom` 8 moved into groups 5 and 6**, because the new build tools were set up with them.
- **React Simple Maps and `lucide-react` moved into group 7**, because their old versions do not support React 19.
- **Brand icons.** `lucide-react` 1 no longer has the Facebook, Instagram, LinkedIn and Twitter icons. The dashboard keeps the old drawings in `BrandIcons.tsx`.
- **ESLint uses `@babel/eslint-parser`**, because `typescript-eslint` does not support TypeScript 7 yet.
- **`reqwest` 0.13 uses `rustls` instead of OpenSSL.** Redirects and sensitive headers behave as before, and HTTP/2 is now used where a server offers it. Servers that only offer outdated ciphers (CBC or DHE) can no longer be reached. This can only affect fetching the icon of a link's destination.
- **Reconnecting to RabbitMQ (agreed on 2026-12-28).** The check for `lapin` showed an older bug: the Management API and Notification Worker never reconnected after RabbitMQ restarted. They now connect again after 5 seconds, like the other services. The API's publisher connects again with the next message, and notifications are retried until RabbitMQ accepts them.
- **ClickHouse query limit (agreed on 2026-12-28).** One dashboard page could send more than the 50 queries ClickHouse allows at once. Click Aggregator API now runs at most 8 per copy and lets the others wait. The server limit is 100, which leaves room for 6 copies, a deployment and the services that write.

## Risks / Trade-offs

- [Service clients such as `lapin`, `redis` and `clickhouse` compile but behave differently] → Run the ignored tests against local services, and follow one click and one notification through the local stack.
- [`lapin` changes how it reconnects or acknowledges] → Restart RabbitMQ while consumers run and confirm that messages still arrive once it is back.
- [Different defaults in `reqwest`, `axum` or `rustls` weaken TLS or change redirects] → Compare features before and after. Link checks and icon fetching have tests for redirects and private addresses that must pass unchanged.
- [New `sha2`, `hmac`, `rand` or `ulid` versions change signatures or identifiers] → Existing tests with fixed expected values must pass without editing those values. Add one where none exists.
- [Tests are changed until they pass during the Vitest move] → Compare test counts: landing 113, admin 182, dashboard 752. Assertions change only with a stated reason.
- [The new build breaks caching or old open tabs on AWS] → Run the publish script's tests, and compare the file layout of the old and new build.
- [A latest version has a defect or does not work with another package] → Use the newest version that works, and list it with the reason in the pull request.
- [Versions move on during the work] → Look up the latest version when a group starts instead of relying on the numbers here.

## Migration Plan

No data migration. Each pull request is deployed like any other release and can be reverted alone, newest first. Groups 5 to 8 in tasks.md build on each other, so an older one can't be reverted without the newer ones.
