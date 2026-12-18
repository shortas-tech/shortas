# Tasks

## 1. API: Cognito tokens

- [x] 1.1 Add `jwt.provider` (default `keycloak`) and `jwt.allowed_clients` to the API settings, with `APP__JWT__*` overrides. Verify with a settings test that the defaults leave Keycloak validation unchanged.
- [x] 1.2 In `middleware/auth.rs`, for Cognito:
  - check the issuer and signature;
  - require `token_use == "access"`;
  - require `client_id` to be in `allowed_clients`;
  - skip the audience check;
  - read roles from `cognito:groups`.
  Verify with unit tests on Cognito-shaped tokens signed with a test key: dashboard access token accepted; ID token, unknown client, wrong issuer and expired token refused with unauthorized; a token with `cognito:groups: ["admin"]` gives `is_admin`.
- [x] 1.3 Fill email and name from the pool's userinfo endpoint when a Cognito token has none. Cache per `sub` for 10 minutes, in a bounded cache, and continue without an email if the call fails. Verify with wiremock tests: one userinfo call for two requests by the same user; a userinfo failure still authenticates; `touch_user_directory` stores the email and `is_admin`.
- [x] 1.4 Check that invitations, billing, domains and the admin audit actor get the email on Cognito. Verify that `cargo test -p api` passes.
  - Done by audit instead of one controller test each. Every one of these reads the email from the `UserProfile` in the depot (`user_email()` or `profile.email`), and only `JwtAuth` puts it there, after `authenticate` has filled the email from userinfo. Controller tests inject a `UserProfile` directly, below the provider, so a Cognito copy of each would test nothing new.
  - End to end, `the_user_directory_gets_the_email_and_admin_flag` sends a Cognito token through the middleware to `/user/me`, which reads `user_email()`, and checks that it returns the userinfo email.
- [x] 1.5 Find which machine clients call the API on AWS today (the `api` client-credentials client) and include them in `allowed_clients`, or record that none do. Verify the decision is written in this file.
  - **Decided 2026-12-18: none do, so `allowed_clients` lists only the dashboard and admin panel clients.** The Cognito `api` client (`client_credentials`) is created by Terraform and output as `api_client_id`, but no service, worker or script reads it.
  - A client-credentials token has no user behind it: its `sub` is the client id. If a machine caller is added later, it needs its own handling rather than a place in `allowed_clients`.

## 2. Web apps: one OIDC client for both providers

- [x] 2.1 Add `oidc-client-ts` to the dashboard and the admin panel and remove `keycloak-js`. Verify that `npm ls keycloak-js` finds nothing in either app.
- [x] 2.2 Add an `auth` module to each app:
  - `init` (silent sign-in on load in the dashboard, required sign-in in the admin panel), `login`, `logout`;
  - `getToken`, renewing through the refresh token;
  - `profile` and `isAdmin` (`realm_access.roles` or `cognito:groups`);
  - Cognito logout to its `/logout` URL (built directly: `oidc-client-ts`'s sign-out needs an end-session endpoint, which Cognito does not publish).
  Settings come from `AUTH_PROVIDER`, `AUTH_AUTHORITY`, `AUTH_CLIENT_ID` and `AUTH_COGNITO_DOMAIN`, with the old `KEYCLOAK_*` variables still accepted. Verify with unit tests for both providers: authority and logout URL built correctly, admin detection, and the old variables mapped.
- [x] 2.3 Move every `keycloak.*` call site in the dashboard to the `auth` module: App startup, the API client's token, profile fields, the suspended screen and sign-out. Verify that the dashboard test suite passes and that `grep -rn "keycloak\." ui/dashboard/src` finds only the module.
  - The grep also finds a comment about the Keycloak account console (`keycloak.v3`) and the dev script name `test-keycloak.sh` in the Keycloak error screen; neither is a call.
- [x] 2.4 Move the admin panel's call sites (App, Layout, api.ts) to its `auth` module. Verify that the admin test suite passes and `tsc` is clean.
- [x] 2.5 On Cognito:
  - Settings → Security shows the Forgot-password guidance instead of the account-console link;
  - the AI assistants page hides its account-console link.
  Verify with dashboard tests for both providers.
- [x] 2.6 Write the new variables in both apps' `entrypoint.sh` and `env.js` defaults, and update the example env files. Verify that a container started with only `KEYCLOAK_*` set still writes a working Keycloak config.
- [x] 2.7 Check on the local Keycloak stack that dashboard sign-in, sign-out, token renewal after expiry, the suspended screen, and admin-panel sign-in work as before, for an administrator and for a non-administrator. Verify by recording the results in the PR. (Done: 18 of 18 checks passed on the local stack; results are in a comment on PR #24.)

## 3. AWS: Cognito and the admin panel

- [x] 3.1 In the Cognito module, add a public `admin` app client: code flow with PKCE, scopes `openid email profile`, callback and logout URLs on `https://admin.<domain>` (plus localhost in dev and budget). Output its id. Add logout URLs to the dashboard client. Fix the scope name in the module README. Verify that `terraform validate` passes for dev, prod and budget.
- [x] 3.2 In each environment:
  - add `admin` to `service_names`, with an ECS service, an ALB target group and host rule for `admin.<domain>`, and a Route53 record;
  - give the dashboard and admin services the `AUTH_*` env vars, replacing the unused `REACT_APP_COGNITO_*`;
  - give the API `APP__JWT__PROVIDER=cognito`, `APP__JWT__ALLOWED_CLIENTS` and `APP__JWT__USERINFO_URL`.
  Verify that `terraform validate` passes for dev, prod and budget. (Done: also added an `admin` target group and listener rule in the ALB module. The `terraform plan` check is deferred, see below.)
- [x] 3.3 Add `admin` to `build-push-images.sh` and to `DEPLOYMENT_ORDER` in `deploy-services.sh`. Verify with a dry run (`bash -n`) and by listing the services each script would handle.
- [x] 3.4 Write `infra/aws/scripts/grant-admins.sh`. It reads the pool id from Terraform outputs, looks up each `ADMIN_EMAILS` user by email, and adds them to the `admin` group, only adding and safe to re-run. Verify with `bash -n` and a run against a stubbed `aws` CLI. (Done: the stubbed run covered an existing member, a new member and an email with no account. The run against a real pool is deferred, see below.)

## 4. Docs

- [x] 4.1 Update `docs/deployment/admin-panel.md`: AWS is available, with its setup steps (apply, deploy, `grant-admins.sh`) and the note that removing the group takes effect when the token expires. Update `docs/deployment/index.md` for Cognito sign-in. Verify that the docs mention no "not available on AWS".
- [x] 4.2 Correct `ui/dashboard/README.md` and `docs/api/index.md` on how sign-in works on each provider. Verify by reading them against the code.

## 5. Deferred: needs the first AWS deployment

AWS is not deployed yet (no environment and no Terraform state), so these checks wait for the first deployment. The code they verify is in this change.

- `terraform plan` for dev shows only the additions and changes of 3.1 and 3.2.
- `grant-admins.sh dev` adds a signed-up user to `admin` in the real pool, and a second run changes nothing.
- On AWS dev, after deploying: a user signs in to the dashboard through Cognito and creates a route; an invitation to their email is accepted; a member of `admin` uses the admin panel, and the audit log shows their email; a non-member is refused; sign-out asks for sign-in on the next visit.

## Workflow follow-up

- Archive the change after review, syncing the `identity-providers`, `admin-panel` and `user-blocking` specs.
