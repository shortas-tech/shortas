# Proposal

## Why

On AWS, Cognito replaces Keycloak, but nothing can sign in there. The dashboard and the admin panel sign in only through Keycloak. The API accepts only Keycloak-shaped tokens: it requires an audience, reads roles from `realm_access`, and takes the email from the token. A Cognito token fails the audience check, and Cognito access tokens carry neither email nor `realm_access`. Terraform already creates a Cognito user pool with an `admin` group and passes Cognito settings to the dashboard, but no code reads them. The admin panel, which shipped Keycloak-only, cannot be offered on AWS until sign-in works there.

## What Changes

- The API accepts Cognito access tokens as well as Keycloak tokens, chosen per environment:
  - it checks the issuer, the token type and the app client;
  - it reads roles from Cognito groups;
  - it looks up the user's email and name from Cognito, because access tokens don't carry them.
- The dashboard and the admin panel sign in through either Keycloak or Cognito, chosen by runtime configuration. One standard OpenID Connect client replaces `keycloak-js` in both apps. Keycloak environments (local, Hetzner) behave as they do today.
- Membership of the Cognito group `admin` makes a user a system administrator, as the Keycloak realm role `admin` does today.
- On Cognito, which has no account console:
  - the dashboard's account-security link is replaced by guidance to reset the password from the sign-in page;
  - signing out uses Cognito's logout endpoint.
- The admin panel is deployed on AWS:
  - a Cognito app client for it;
  - an ECS service, an ALB host rule and a DNS record for `admin.<domain>`;
  - entries in the image build and service deploy scripts;
  - a script that grants the `admin` group to the emails in `ADMIN_EMAILS`.
- The deployment docs drop "not available on AWS yet" for the admin panel and describe the AWS setup.

Out of scope:
- The MCP server on AWS, which stays off there.
- A DynamoDB version of the deleted-route cleanup, a follow-up to PR #23.
- An automated AWS deploy workflow.

## Capabilities

### New Capabilities
- `identity-providers`: signing in to the Shortas web apps and authenticating to the API through either Keycloak or Cognito, with the same user identity, email and administrator role on both.

### Modified Capabilities
- `admin-panel`: "Administrator-only access" defines a system administrator independently of the provider: the Keycloak realm role `admin`, or membership of the Cognito group `admin`.
- `user-blocking`: "Administrator blocks a user" refuses to block a system administrator, whatever their provider, instead of naming the Keycloak realm role.

## Impact

- **API:** `api/src/presentation/middleware/auth.rs` (claims, validation, roles, email lookup), `api/src/domain/entities/user.rs` (`is_admin`), JWT settings and their tests.
- **Dashboard:** `ui/dashboard/src/config/keycloak.ts`, `runtimeEnv.ts` and `entrypoint.sh`, every `keycloak.*` call site (sign-in, token refresh, profile fields, sign-out), and the Settings security link and AI assistants' account-console link. Dependency change: `keycloak-js` is replaced by an OpenID Connect client library.
- **Admin panel:** the same changes in `ui/admin`, including the administrator check.
- **AWS infrastructure:**
  - Terraform under `infra/aws/terraform`: the Cognito module and the dev, prod and budget environments;
  - `infra/aws/scripts/build-push-images.sh` and `deploy-services.sh`;
  - a new script that grants the admin group.
- **Docs:** `docs/deployment/index.md`, `docs/deployment/admin-panel.md`, `ui/dashboard/README.md` and `infra/aws/terraform/modules/cognito/README.md`, whose scope name is wrong.
- **Keycloak environments:** no behavior change, but sign-in in both apps moves to a new client library, so local and Hetzner sign-in must be checked again.
- **Depends on:** the admin panel (PR #22), on which this branch is based.
- **Not verified on AWS yet:** AWS is not deployed, so `terraform plan`, a real `grant-admins.sh` run and the AWS integration check wait for the first deployment (`tasks.md`, section 5).
