# Design

## Context

See proposal.md (Why). Current state, from the code:

- **Web apps:** the dashboard and the admin panel each have their own copy of `config/keycloak.ts` and `runtimeEnv.ts`, both using `keycloak-js` with PKCE. The dashboard uses `check-sso` and the admin panel `login-required`.
  - Calls used: `init`, `login`, `logout`, `updateToken`, `token`, `authenticated`, `hasRealmRole`.
  - Token fields used: `sub`, `email`, `name`, `preferred_username`, `realm_access`.
  - The dashboard also links to the Keycloak account console in two places: the Settings security card and the AI assistants page.
- **Runtime configuration:** each container's `entrypoint.sh` writes `env.js` from environment variables. It writes only `KEYCLOAK_*` and URL variables. Terraform sets `REACT_APP_COGNITO_ISSUER_URL` and `REACT_APP_COGNITO_CLIENT_ID` on the dashboard, but nothing reads them.
- **API** (`middleware/auth.rs`):
  - Validates the token against a JWKS, issuer and a required audience (`jwt.*` settings).
  - Reads roles from `realm_access.roles`; `is_admin` means those roles contain `admin`.
  - `touch_user_directory` upserts the user row, including `is_admin`, every 10 minutes, and skips tokens without an email.
  - Email from the token is used by the user directory, invitations, billing, domains and the admin audit actor.
- **Cognito** (`infra/aws/terraform/modules/cognito`):
  - A user pool with sign-in by email.
  - A public `dashboard` client using the code flow with scopes `openid email profile`.
  - A `client_credentials` `api` client and a `management-api` resource server.
  - Groups `admin` and `user`.
  - No admin-panel client.
- **AWS hosting:** UI apps run as ECS Fargate services behind the ALB, one host rule each. The `admin` app has no ECR repo, service, host rule or DNS record. Deploys are manual, through `infra/aws/scripts`.

What Cognito tokens look like:
- **Access tokens** have `token_use: access`, `client_id`, `sub`, `username`, `scope` and `cognito:groups`. They have no `aud`, no `email` and no `name`.
- **ID tokens** have `aud` set to the client id, plus `email` and `cognito:groups`.
- **Discovery** (`/.well-known/openid-configuration`) publishes no `end_session_endpoint`. Logout is `https://<domain>/logout?client_id=…&logout_uri=…`.

## Goals / Non-Goals

**Goals:**
- One sign-in code path in each web app, working for both providers.
- One token-validation path in the API, with provider-specific claim mapping.

**Non-Goals:**
- Supporting both providers in one environment.
- Moving existing users between providers.
- Branding Cognito's managed login pages. The `auth-pages-branding` spec stays Keycloak-only.
- Making the MCP server work on Cognito.

## Decisions

### 1. Replace `keycloak-js` with `oidc-client-ts` in both apps

Each app gets an `auth` module that wraps `oidc-client-ts` `UserManager` and exposes what the call sites use today:
- `init`, `login` and `logout`;
- `getToken`, which renews the token when it is close to expiry;
- `profile` (`sub`, `email`, `name`, `username`);
- `isAdmin`.

Call sites switch from `keycloak.*` to this module.

The module takes its provider settings from `env.js`:
- `AUTH_PROVIDER` (`keycloak` or `cognito`);
- `AUTH_AUTHORITY` (the issuer URL);
- `AUTH_CLIENT_ID`;
- for Cognito, `AUTH_COGNITO_DOMAIN`, used for logout.

The existing `KEYCLOAK_URL`, `KEYCLOAK_REALM` and `KEYCLOAK_CLIENT_ID` stay accepted and map to the Keycloak authority, so current Hetzner and local env files keep working.

Sessions:
- `check-sso` becomes a silent sign-in attempt on load (`signinSilent`), falling back to showing the signed-out state, as now.
- Renewal uses the refresh token (`automaticSilentRenew` with refresh tokens). This works on both providers and avoids iframe-based silent renew, which Cognito does not support.

Alternatives considered:
- **Keep `keycloak-js` and add AWS Amplify for Cognito.** Two sign-in paths in each app would have to be kept in step, and Amplify is large.
- **Use `keycloak-js` against Cognito.** It needs Keycloak's URL layout and adapter features, so it does not work.

### 2. The web apps send the access token; the API maps claims per provider

The apps send the access token as the bearer, on both providers. The API gets a `jwt.provider` setting (`keycloak` by default):

- **Keycloak:** unchanged. The API checks issuer and audience and reads roles from `realm_access.roles`.
- **Cognito:**
  - Check the issuer and the signature against the pool's JWKS.
  - Require `token_use == "access"`.
  - Require `client_id` to be in `jwt.allowed_clients`: the dashboard and admin panel client ids, plus any machine clients that call the API today.
  - Skip the audience check, since access tokens have no `aud`.
  - Read roles from `cognito:groups`.

Both paths produce the same `UserProfile`, so `is_admin`, `require_admin` and blocking need no change.

Alternatives considered:
- **Send ID tokens.** They carry email and `aud`, but ID tokens are not meant for API authorization, and their `aud` is the client, not the API.
- **A pre-token-generation Lambda that adds email and `aud` to access tokens.** Adding claims to access tokens needs the Cognito Essentials or Plus tier, plus a Lambda to deploy and monitor.

### 3. Email and name come from Cognito's userinfo endpoint, cached

When a validated Cognito token has no email, the API calls the pool's `/oauth2/userInfo` with that token and fills `email` and `name` in the profile. Results are cached per `sub` for 10 minutes, matching the directory refresh, with a bounded cache.

If userinfo fails, the request continues without an email: the same behaviour as a Keycloak token without email today. Endpoints that need an email then refuse as they already do.

The dashboard's `openid email profile` scopes are what let userinfo return the email.

Alternatives considered:
- **Read the email from the `users` table.** The row is created from the token's email in the first place, so it can't bootstrap a new user.
- **Call the Cognito admin API** (`AdminGetUser`). It needs IAM credentials and the user pool id in the API, and gives no more than userinfo does for this.

### 4. The administrator is the Cognito group `admin`, granted by script

The group already exists in Terraform.

`infra/aws/scripts/grant-admins.sh` adds the users named in `ADMIN_EMAILS` to the group with `aws cognito-idp admin-add-user-to-group`, looking each user up by email. Like `admin-setup.sh`, it is idempotent and only adds. It reads the pool id from Terraform outputs.

Group changes reach the token on its next refresh. Access tokens last one hour by default, which is why the spec says "within the lifetime of the user's current token".

### 5. The admin panel on AWS mirrors the dashboard

Terraform:
- a public Cognito app client `admin`: code flow, PKCE, callback and logout URLs on `https://admin.<domain>`, and localhost in dev and budget;
- `admin` in `local.service_names`, for an ECR repo and an ECS service;
- an ALB target group and host rule for `admin.<domain>`;
- a Route53 record;
- the auth env vars for the service.

The API's `jwt.allowed_clients` gets both client ids. The build and deploy scripts add `admin` to their service lists.

### 6. Cognito-only user interface differences

- Settings → Security shows the Forgot-password guidance in place of the account-console link (spec: identity-providers).
- The AI assistants page hides its account-console link on Cognito. MCP is off on AWS anyway.
- Sign-out builds Cognito's logout URL itself, since discovery lacks `end_session_endpoint`: the app removes the local session and sends the browser to `/logout?client_id=…&logout_uri=…`.

## Risks / Trade-offs

- **Sign-in on Keycloak changes library**, which could break local and Hetzner sign-in. → Keep the call-site surface the same; cover the auth module with unit tests for both providers; and re-run the local end-to-end sign-in, suspension and admin flows before merging.
- **Userinfo adds a network call** on the first request per user every 10 minutes, and a Cognito outage would hide emails. → The bounded per-`sub` cache, and degrading to "no email" rather than refusing the request.
- **Refresh-token renewal keeps refresh tokens in browser storage.** → `oidc-client-ts` keeps them in session storage by default. That is the same exposure as `keycloak-js` keeping tokens in memory plus its silent iframe, and it is acceptable for public PKCE clients. Refresh-token lifetimes stay as configured in Cognito and Keycloak.
- **Group removal is not immediate:** the user keeps admin until their token expires, up to an hour. → Documented. Blocking an administrator first requires removing the group, which is the safer order anyway.
- **Not verifiable locally:** there is no local Cognito. → Unit tests use Cognito-shaped tokens signed with a test key, with a wiremock JWKS and userinfo. A dev AWS environment check is a task.

## Migration Plan

1. Merge with `jwt.provider` defaulting to `keycloak` and the UI accepting the old `KEYCLOAK_*` variables: nothing changes on Hetzner or local.
2. On AWS dev: `terraform apply` (admin client, service, host rule, DNS, env vars), build and push the images, deploy the services, run `grant-admins.sh`, then check sign-in, the API and the admin panel.
3. The same on prod.

Rollback: on AWS, redeploy the previous images (sign-in did not work there before). On Keycloak environments, roll back the images; no data changes are involved.
