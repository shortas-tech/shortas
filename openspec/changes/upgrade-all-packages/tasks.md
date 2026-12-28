# Tasks

Each group is one pull request on its own branch from `main`. "Rust tests" means `make test` plus the ignored tests that the group touches, run against local services. Record the test counts in the pull request.

## 1. Rust compiler

- [x] 1.1 Check whether `rust:1.101-slim-trixie` is on Docker Hub, choose 1.101 or 1.100 as described in design.md, and verify that the chosen image can be pulled
- [x] 1.2 Record the number of passing and ignored Rust tests before any change, and verify the ignored ones run against local services or note which can't
- [x] 1.3 Add `rust-toolchain.toml` at the repository root and verify that `rustc --version` shows the pinned version in the root and in `redirect`
- [x] 1.4 Set `RUST_VERSION` in all 13 Dockerfiles and verify that every image builds without downloading a second compiler and that its program starts
- [x] 1.5 Fix new compiler warnings and verify that `make build` shows none and `make test` passes
- [x] 1.6 Describe the two places where Rust is pinned in `docs/develop/contributing.md` and verify that the documentation check passes

## 2. Compatible updates and clean-up

- [x] 2.1 Remove the five unused Rust packages from all manifests and verify that both workspaces build, including tests and benchmarks
- [x] 2.2 Update both lock files to the latest compatible versions and verify that packages used by both workspaces have the same version, and that the Rust tests pass
- [ ] 2.3 Update the CI actions to their latest major versions after reading their breaking changes, and verify that the documentation, guide and Terraform workflows pass on the pull request
- [ ] 2.4 List which updated actions run only after a merge or a release (`rust.yml`, `docker-publish.yml`, `release-aws.yml`) in the pull request, and verify the first two on the next merge
- [x] 2.5 Update the two fonts of the customer guide and verify that `npm run build` and `npm test` pass in `ui/docs`

## 3. Breaking Rust updates: libraries

- [x] 3.1 Update `sha2`, `hmac`, `base64`, `rand` and `ulid`, and verify that tests with fixed expected values cover signatures and hashes and pass with those values unchanged
- [x] 3.2 Update `rcgen` and `x509-parser` and verify the certificate tests of Cert Bot, Click Router and Click Router API
- [x] 3.3 Update `validator`, `scraper`, `qrcode` and `mimalloc`, and verify the Rust tests and that a generated QR code can be scanned
- [x] 3.4 Update `maxminddb` and verify the location tests with the pinned databases, and that its security alert no longer applies
- [x] 3.5 Update `prometheus` and verify that the metric names on each `/metrics` page are unchanged and that `protobuf` 2 is gone from the lock file
- [x] 3.6 Update `mockall` and `criterion` and verify that the tests pass and all benchmarks compile

## 4. Breaking Rust updates: HTTP and services

- [x] 4.1 Update `axum`, `axum-server`, `tower-http` and `tower-cookies` in Click Router, and verify redirects, cookies, HTTPS and the start page in a running router
- [x] 4.2 Update `reqwest` in both workspaces, compare its TLS and redirect settings before and after, and verify the tests for link checks, icon fetching and Polar
- [x] 4.3 Update `sqlx`, check each query built at runtime as described in design.md, and verify all tests that need PostgreSQL and that the migrations run on an empty and on an existing database
- [x] 4.4 Check whether `rsa` is still in the root lock file and verify the result against the open security alert
- [x] 4.5 Update `lapin` in all publishers and consumers, and verify that messages arrive in each queue and that consumers recover after a restart of RabbitMQ
- [x] 4.6 Update `redis` and verify session detection against a local Redis, with and without TLS
- [x] 4.7 Update `clickhouse` and verify the ClickHouse tests, and that clicks and conversions are written and read
- [x] 4.8 Update `rdkafka` and verify that Click Router builds and its image starts
- [x] 4.9 Follow a click from redirect to statistics and a notification to the inbox on the local stack, and verify that both arrive

## 5. Web build: landing page

- [ ] 5.1 Record the test count, the file list and the size of the current build, and verify that the 113 tests pass before the change
- [ ] 5.2 Replace `react-scripts` with Vite as described in design.md, and verify that `npm run build` writes hashed files to `build/static` and that `env.js` loads before the app
- [ ] 5.3 Move the tests to Vitest and verify that 113 tests pass with unchanged assertions
- [ ] 5.4 Add the type check to `build` and a `lint` script with the React Hooks rules, and verify that each fails on a deliberate mistake
- [ ] 5.5 Move the image to Node 26 and verify that it builds, that settings from the environment reach the page, and that the page matches the old one in a browser on desktop and mobile
- [ ] 5.6 Run `infra/aws/scripts/tests/publish_site_test.sh` and the function tests of the Terraform site module, and verify that the new file layout fits both

## 6. Web build: admin panel and dashboard

- [ ] 6.1 Move the admin panel in the same way, and verify that 182 tests pass, the image builds with Node 26 and `npm ci`, and an administrator can sign in
- [ ] 6.2 Move the dashboard in the same way, including its proxy and the `d3-color` override, and verify that 752 tests pass and the image builds with Node 26 and `npm ci`
- [ ] 6.3 Verify in a browser that the dashboard signs in with Keycloak, creates a link, and shows statistics, the map and a QR code
- [ ] 6.4 Move the customer guide's image and workflow to Node 26 and verify that its build and tests pass
- [ ] 6.5 Remove the overrides that are no longer needed, and verify with `npm audit` that no finding comes from `react-scripts`
- [ ] 6.6 Update the commands and Node version in `docs/develop/contributing.md`, the READMEs of the web apps and `.claude/skills/agy-explore/SKILL.md`, and verify that each command runs as written

## 7. Web packages: TypeScript and React

- [ ] 7.1 Update TypeScript and the type packages in the three web apps, replace compiler options that no longer exist, and verify that the type check and tests pass
- [ ] 7.2 Update React in the admin panel and dashboard to 19 and in the landing page to the latest version, and verify that the tests pass without new console warnings
- [ ] 7.3 Update the Testing Library packages in the three web apps and verify that the test counts are unchanged

## 8. Web packages: router, charts and the rest

- [ ] 8.1 Update React Router to 7 in the admin panel and dashboard, and verify deep links, the back button, sign-in redirects and that its security alerts no longer apply
- [ ] 8.2 Update Recharts and React Simple Maps in the dashboard, and verify the charts and map in a browser on desktop and mobile
- [ ] 8.3 Update `lucide-react` and verify that no icon is missing or renamed in the admin panel and dashboard
- [ ] 8.4 Remove `date-fns` and `react-bootstrap` from the dashboard and update `bootstrap` and `web-vitals`, and verify that the build and tests pass
- [ ] 8.5 Compare all packages with their latest versions once more, and verify that each one still behind is listed with a reason in the pull request
- [ ] 8.6 Run all Rust and web tests, build every image and start the local stack, and verify that the check from 4.9 and the check from 6.3 still pass
