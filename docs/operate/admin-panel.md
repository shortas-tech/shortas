# Admin panel

The admin panel (`ui/admin`) is a web app for the people who run Shortas. Customers never see it.

Only system administrators can use it: people with the role `admin` in Keycloak, or in the group `admin` in Cognito on AWS. The API checks this on every request, so nobody gains access by finding the address. Owners and Admins of a workspace are customers, not system administrators.

| Where Shortas runs | Address |
|---|---|
| Local | <http://localhost:3003> |
| Hetzner, both | `https://$ADMIN_HOSTNAME`. Point it at the same address as the dashboard. |
| AWS | `https://admin.<domain>` |

If you can, limit who reaches the address, for example with a `remote_ip` matcher in Caddy or a firewall rule for your office or VPN.

## Give someone access

They first sign up in the dashboard, like a customer. Then:

### Keycloak

1. Add their email address to `ADMIN_EMAILS`, separated by commas, in `.env` on the server that runs Keycloak. With four servers, that is the platform node.
2. Run the setup again, in the directory of the Compose file. With four servers, add `-f docker-compose.platform.yml` after `docker compose`:

   ```bash
   docker compose up -d --force-recreate keycloak-realm-setup
   docker compose logs keycloak-realm-setup | grep admin:
   ```

   It says `admin: <email> has the admin role`, or that nobody with this email has signed up yet.
3. If they were signed in to the panel, they sign out and in again.

You can also do it in Keycloak's admin console: **Users**, the person, **Role mapping**, **Assign role**, and there the realm role `admin`.

**To take access away,** remove the role in the same place. Removing the address from `ADMIN_EMAILS` isn't enough. It takes effect within 5 minutes.

Locally, `testuser` is an administrator already. To add someone else, change `ADMIN_EMAILS` in `infra/custom/docker-compose.yml` and use the service name `keycloak-smtp-setup` in the commands above.

### AWS

The pool's ID is the output `cognito_user_pool_id` of `environments/<env>/platform`:

```bash
USER_POOL_ID=<pool id> ADMIN_EMAILS="ana@example.com,joe@example.com" infra/aws/scripts/grant-admins.sh dev
```

You can run it again. It only adds people, and names those who haven't signed up yet.

**To take access away:**

```bash
aws cognito-idp admin-remove-user-from-group --user-pool-id <pool id> --username <username> --group-name admin
```

Joining and leaving the group take effect within an hour.

## If signing in fails

- **"Not a system administrator":** the person doesn't have the role, or signed in before they got it.
- **"Invalid parameter: redirect_uri":** `ADMIN_HOSTNAME` isn't set in `.env` on the server that runs Keycloak. Set it and run the setup as above.

The panel has a sign-in of its own, so signing out of the dashboard doesn't sign you out of the panel.

## What you find where

| Page | What you see | What you can do |
|---|---|---|
| Overview | Users, links and plans in numbers, and what waits for a decision | |
| Review | Links that the safety check blocked, longest waiting first | Allow a link, or keep it blocked |
| Users | Plan, limits, use and workspaces of each person | Change the plan, grant extra features or limits, block or unblock |
| Workspaces | Members and pending invitations | |
| Domains | DNS, certificate, plan and owner of each domain | |
| Plans | What each plan allows and how many people have it | Create, change, delete, or make it the default |
| Routes | Links, their status and safety check | Block, unblock, allow, keep blocked |
| Audit | Every change by an administrator: who, when, why, and the values before and after | |

If a change can't be written to the audit log, it isn't made.

## Blocks

A block takes effect within a minute.

- **Block a link:** visitors see the blocked page. The owner sees that an administrator blocked it, and can't undo that.
- **Block a user:** all links in workspaces they own are blocked, and the API refuses their requests. They can still sign in, and the dashboard tells them to contact support, at the address in its setting `REACT_APP_SUPPORT_EMAIL`.

Blocking a user also stops their API keys, within 30 seconds. Disabling their sign-in in Keycloak or Cognito doesn't: their keys keep working. So block them here when someone must lose all access.

Administrators can't be blocked. Take the role away first; on AWS, wait until that has taken effect.

## Plans

- **New values apply to everyone on the plan.** Before you save, the panel shows how many people that affects, and how many links would stop or start working. Raising a limit again restores what a lower one suspended.
- **Large plans take a while,** because at most 100 people are checked every 5 seconds. Blocks wait in the same queue, so don't change a plan with thousands of people when you may need to block someone quickly.
- **The price is only a text.** What people pay is set in Polar. The landing page has a copy of the price and limits in `ui/landing/src/components/Pricing.tsx`.
- **A plan's key can't be changed,** because the billing settings connect it to a product in Polar. To sell a new plan, [add its key there](../../api/README.md#billing) and give the plan its price: upgrades are offered from the cheapest plan to the most expensive, in the order at the API's last start. A plan that is connected can't be deleted.

## When a customer's domain doesn't work

Find it in **Domains**, by its name or the customer's email. Each possible cause has its own line:

- **DNS:** what the last check found, and when the next one is due. A failed check doesn't stop links: they work as long as the domain points at Shortas. If the next check is overdue, Domain Verifier has stopped.
- **Certificate:** without one, browsers warn visitors. The reason is in the logs of Cert Bot. "Unknown" means that Click Router API didn't answer.
- **Plan:** links on a domain that the owner's plan doesn't allow stop working until it does.
- **Owner:** if they are blocked, links in their workspaces stop. Links on their domain in someone else's workspace keep working.

## Settings of the container

It reads them when it starts. On AWS, Terraform writes them to the site's `env.js`.

| Variable | Value |
|---|---|
| `REACT_APP_PROXY_API_URL` | public address of the Management API, without `/api/v1` |
| `REACT_APP_DASHBOARD_URL` | address of the dashboard |
| `REACT_APP_KEYCLOAK_URL` | public address of Keycloak |
| `REACT_APP_KEYCLOAK_REALM` | the realm, `shortas-dev` unless you renamed it |
| `REACT_APP_KEYCLOAK_CLIENT_ID` | `shortas-admin` |
| `REACT_APP_AUTH_PROVIDER` | `cognito` on AWS; leave it out for Keycloak |
| `REACT_APP_AUTH_AUTHORITY`, `REACT_APP_AUTH_CLIENT_ID`, `REACT_APP_AUTH_COGNITO_DOMAIN` | Cognito only: address of the user pool, the panel's client and the sign-in domain |
