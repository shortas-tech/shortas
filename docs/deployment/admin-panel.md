---
title: Admin panel
permalink: /deployment/admin-panel/
---

# Admin panel

The admin panel (`ui/admin`) is a separate web app for the people who run Shortas. It shows:

- users, in total and per plan;
- plans, with what each allows and how many users are on it;
- routes by how they are served;
- the routes blocked by a safety check that wait for a decision;
- the [audit log](/api/#audit-log) of administrators' changes.

From it an administrator can edit plans, change a user's plan, grant extra features or limits, block a user or a route, and allow a flagged route or keep it blocked. Customers never see it; it uses the [administration endpoints](/api/#administration) of the API.

Only system administrators can use it: users with the `admin` realm role in Keycloak, or, on AWS, members of the Cognito group `admin`. The API checks this on every request, so the panel being reachable gives nobody access. Workspace Owners and Admins are customers, not system administrators: the role is separate.

## Where it runs

| Target | Address | Image |
|---|---|---|
| Local | `http://localhost:3003` (`ui/docker-compose.yml`, or `npm start` in `ui/admin`) | built from `ui/admin` |
| Hetzner budget | `https://$ADMIN_HOSTNAME` (`infra/hetzner-budget`) | `${IMAGE_REGISTRY}/admin` |
| Hetzner | `https://$ADMIN_HOSTNAME`, on both app nodes (`infra/hetzner/docker-compose.app.yml`) | `${IMAGE_REGISTRY}/admin` |
| AWS | `https://admin.<domain>` (S3 and CloudFront, see [AWS](#aws)) | none: static files |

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

## Plans

On a plan's page an administrator can change its name, price and values, make it the default, or delete it.

- **Saving new values affects everyone on the plan.** The panel first shows how many users are affected, what would be suspended or restored, and how many links would stop or start redirecting. Raising a limit again restores what a lower one suspended.
- **Large plans take a while.** Users are re-checked in the background, up to 100 every 5 seconds, and blocks set from the panel wait in the same queue. Edit the values of a plan with thousands of users when no urgent block is expected.
- **The price is only shown to customers.** To change what is charged, change the product in Polar. The landing page has its own copy of the price and limits, in `ui/landing/src/components/Pricing.tsx`.
- **The key cannot be changed**, because the billing configuration links Polar products to plan keys. To sell a new plan, add its key to that configuration and restart the API. A linked plan cannot be deleted.

## Looking into a domain

When a customer says that their domain doesn't work, open it from **Domains**, searching by its name or the customer's email. Its page shows each possible cause on its own:

- **DNS:** the result of the last check, why it failed, and when the next one is due. The records the domain needs are listed below, as the customer sees them. A failed check doesn't stop links by itself: they work as long as the domain points at the service. If the next check is shown as overdue, the domain verification service has stopped.
- **Certificate:** without a valid one, visitors get a browser warning over HTTPS. The panel doesn't show why a certificate could not be issued: look in the logs of `cert-bot`. "Unknown" means that the router's API didn't answer.
- **Plan:** links on a domain suspended by plan stop redirecting until the owner's plan allows it again.
- **Owner:** blocking a user stops the links in workspaces they own. Links on their domain from someone else's workspace keep working.

The number of routes leads to the domain's links, each with its own status. The panel can't change domains or workspaces.

## Blocks

Blocks set from the panel are served by Click Router within a minute:

- **A blocked route** shows visitors the blocked page, with the reason `admin`. Its owner sees in the dashboard that an administrator blocked it and cannot unblock it.
- **A blocked user** has every route in the workspaces they own served as blocked. The API refuses their requests with `403 ACCOUNT_SUSPENDED`, and the dashboard tells them to contact support. They can still sign in.

The dashboard's support address is `REACT_APP_SUPPORT_EMAIL`, `support@shortas.com` by default.

Every change made from the panel is in the audit log with who made it, when, the reason and the values before and after. If the audit entry cannot be written, the change is not made.

## AWS

The AWS deployment signs users in with Cognito. There, a system administrator is a member of the Cognito group `admin`, which Terraform creates. The panel has its own app client and is served at `https://admin.<domain>`.

1. Create the environment as the [runbook](https://github.com/FlyingCow/shortas/tree/main/infra/aws/terraform) describes. Terraform creates the panel's app client, bucket, CloudFront distribution and DNS record, and writes the sign-in settings to its `env.js`.

2. Upload the built panel to its bucket, `admin` in the `site_buckets` output. Leave out `env.js`.

3. Have each administrator sign up in the dashboard, then add them to the group. The pool's ID is the `cognito_user_pool_id` output of `environments/<env>/platform`:

   ```bash
   USER_POOL_ID=<pool id> ADMIN_EMAILS="ana@example.com,joe@example.com" infra/aws/scripts/grant-admins.sh dev
   ```

   The script only adds people and can be re-run. It reports anyone who has not signed up yet.

Group changes take effect when the person's access token is next refreshed, within an hour. Removing someone from the group therefore does not end their access at once. To block an administrator, first remove them from the group; once their token has been refreshed, block them from the panel:

```bash
aws cognito-idp admin-remove-user-from-group --user-pool-id <pool id> --username <username> --group-name admin
```

Cognito has no account console. Users change their password with **Forgot password** on the sign-in page, and the dashboard says so in Settings.
