---
title: Admin panel
permalink: /deployment/admin-panel/
---

# Admin panel

The admin panel (`ui/admin`) is a separate web app for the people who run Shortas. It shows:

- users, in total and per plan;
- routes by how they are served;
- the [audit log](/api/#audit-log) of administrators' changes.

From it an administrator can change a user's plan, grant extra features or limits, and block a user or a route. Customers never see it; it uses the [administration endpoints](/api/#administration) of the API.

Only system administrators can use it: users with the `admin` realm role in Keycloak, or, on AWS, members of the Cognito group `admin`. The API checks this on every request, so the panel being reachable gives nobody access. Workspace Owners and Admins are customers, not system administrators: the role is separate.

## Where it runs

| Target | Address | Image |
|---|---|---|
| Local | `http://localhost:3003` (`ui/docker-compose.yml`, or `npm start` in `ui/admin`) | built from `ui/admin` |
| Hetzner budget | `https://$ADMIN_HOSTNAME` (`infra/hetzner-budget`) | `${IMAGE_REGISTRY}/admin` |
| Hetzner | `https://$ADMIN_HOSTNAME`, on both app nodes (`infra/hetzner/docker-compose.app.yml`) | `${IMAGE_REGISTRY}/admin` |
| AWS | `https://admin.<domain>` (ECS service `admin`, see [AWS](#aws)) | ECR `<env>/admin` |

The image is published with the others (`.github/images.json`, service `admin`). Like the dashboard, it reads its settings when the container starts:

| Variable | What |
|---|---|
| `REACT_APP_KEYCLOAK_URL` | Keycloak's public URL |
| `REACT_APP_KEYCLOAK_REALM` | The realm, `shortas-dev` unless you renamed it |
| `REACT_APP_KEYCLOAK_CLIENT_ID` | `shortas-admin` |
| `REACT_APP_AUTH_PROVIDER` | `cognito` on AWS; leave unset for Keycloak |
| `REACT_APP_AUTH_AUTHORITY`, `REACT_APP_AUTH_CLIENT_ID`, `REACT_APP_AUTH_COGNITO_DOMAIN` | Cognito only: the user pool's issuer URL, the admin panel's app client and the managed login domain. Terraform sets them. |
| `REACT_APP_PROXY_API_URL` | The API's public URL, without `/api/v1` |
| `REACT_APP_DASHBOARD_URL` | The customer dashboard's URL |

On Hetzner, Caddy serves it at `ADMIN_HOSTNAME` with automatic TLS, like the dashboard. Point that hostname's DNS at the same address as the dashboard's. The panel asks search engines not to index it. If you can, also limit who can reach the hostname, for example with a Caddy `remote_ip` matcher or a firewall rule for your office or VPN.

## Signing in

The panel has its own Keycloak client, `shortas-admin`. It is public, uses PKCE, and its tokens carry the `shortas-api` audience. Because it is a separate client, signing out of the dashboard does not sign you out of the panel, and the reverse.

- **New realms** get the client and the `admin` role from `infra/custom/keycloak/realm-export.json`.
- **Realms that already exist** are not changed by the import. The realm setup container runs `infra/custom/keycloak/admin-setup.sh` on every Keycloak start, which creates the role and the client if they are missing.

On Hetzner, the same script lets the client redirect only to `https://$ADMIN_HOSTNAME`. Set `ADMIN_HOSTNAME` in `.env.platform` (Hetzner) or `.env` (Hetzner budget). Without it, the client only accepts `localhost:3003` and signing in on the server fails with "Invalid parameter: redirect_uri".

Someone without the role who signs in sees "Not a system administrator" and nothing else.

## Making someone an administrator

1. They sign up on the dashboard like any customer.
2. Add their email to `ADMIN_EMAILS` (comma-separated) in `.env.platform` (Hetzner) or `.env` (Hetzner budget), then restart the realm setup container:

   ```bash
   docker compose up -d --force-recreate keycloak-realm-setup
   ```

   Its log shows `admin: <email> has the admin role`, or that no user has that email yet.

3. They sign out of the panel and in again, so their token carries the role.

You can also do it by hand in the Keycloak admin console: **Users**, the user, **Role mapping**, **Assign role**, then filter by realm roles and choose `admin`.

**To revoke the role,** unassign it in the same place. Removing an email from `ADMIN_EMAILS` does not remove the role. The user keeps access until their access token expires, which takes at most 5 minutes.

Locally, the seeded `testuser` (password `testpassword`) already has the role. If your local Keycloak was created before the admin panel existed, recreate the setup container as in step 2 to add the client, the role and `testuser`'s role. Without a fresh realm, `testuser` gets the role from `ADMIN_EMAILS` in `infra/custom/docker-compose.yml`. On Hetzner the realm setup deletes `testuser`, so grant the role to real accounts.

Administrators cannot be blocked from the panel, and nobody can block themselves.

## Blocks

Blocks set from the panel are served by Click Router within a minute:

- **A blocked route** shows visitors the blocked page, with the reason `admin`. Its owner sees in the dashboard that an administrator blocked it and cannot unblock it.
- **A blocked user** has every route in the workspaces they own served as blocked. The API refuses their requests with `403 ACCOUNT_SUSPENDED`, and the dashboard tells them to contact support. They can still sign in.

The dashboard's support address is `REACT_APP_SUPPORT_EMAIL`, `support@shortas.com` by default.

Every change made from the panel is in the audit log with who made it, when, the reason and the values before and after. If the audit entry cannot be written, the change is not made.

## AWS

The AWS deployment signs users in with Cognito. There, a system administrator is a member of the Cognito group `admin`, which Terraform creates. The panel has its own app client and is served at `https://admin.<domain>`.

1. Apply Terraform. It creates the admin panel's app client, ECS service, load balancer rule and DNS record, and sets the sign-in settings for the panel, the dashboard and the API:

   ```bash
   infra/aws/scripts/deploy-infra.sh dev apply
   ```

2. Build and deploy the images. `admin` is in both scripts' service lists:

   ```bash
   infra/aws/scripts/build-push-images.sh dev
   infra/aws/scripts/deploy-services.sh dev
   ```

3. Have each administrator sign up in the dashboard, then add them to the group:

   ```bash
   ADMIN_EMAILS="ana@example.com,joe@example.com" infra/aws/scripts/grant-admins.sh dev
   ```

   The script only adds people and can be re-run. It reports anyone who has not signed up yet.

Group changes take effect when the person's access token is next refreshed, within an hour. Removing someone from the group therefore does not end their access at once. To block an administrator, first remove them from the group; once their token has been refreshed, block them from the panel:

```bash
aws cognito-idp admin-remove-user-from-group --user-pool-id <pool id> --username <username> --group-name admin
```

Cognito has no account console. Users change their password with **Forgot password** on the sign-in page, and the dashboard says so in Settings.
