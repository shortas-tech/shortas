# Deployment

The same service images run everywhere. What differs is how many servers there are, and who runs the databases.

| | Servers | Databases | Keeps running when a server fails | Cost | Steps |
|---|---|---|---|---|---|
| Local | your machine | in containers | no | free | [Local setup](../develop/setup.md) |
| Hetzner budget | 1 | in containers | no | about €20 a month | [`infra/hetzner-budget`](../../infra/hetzner-budget/README.md) |
| Hetzner | 4, and 2 load balancers | in containers on one server | dashboard, API and redirects, but not the databases or the click processing | about €220 to 250 a month | [`infra/hetzner`](../../infra/hetzner/README.md) |
| AWS | managed (ECS Fargate) | managed, except ClickHouse | `prod`: all but statistics | see [its README](../../infra/aws/terraform/README.md#before-prod) | [`infra/aws/terraform`](../../infra/aws/terraform/README.md) |

The budget setup suits a demo or little traffic. It uses the same images and names of settings as the setup with four servers, so moving up means adding servers. The README of the latter shows [which service runs where](../../infra/hetzner/README.md).

Not every service of Shortas may run in several copies, whatever the target:

| Copies | Services |
|---|---|
| Any number | Click Router, `pages`, Click Router API, Click Aggregator API, Management API, Domain Verifier, Route Verifier, Route Icon Worker, Notification Worker, and the web pages: dashboard, admin panel, landing page and docs |
| Only one | Click Tracker, Click Aggregator, Conversion Attributor and Cert Bot |
| One is enough | Billing Sync: a second copy would only make the same comparison again |

Copies can be restarted one after another without failed requests if the load balancer follows their readiness and `APP__SHUTDOWN__ACCEPT_SECONDS` is longer than it takes to notice. The default is 0. How the work is shared is described in [Architecture](../develop/architecture.md#several-copies).

## AWS

Terraform creates two networks for each environment. Click Router, the `pages` service and the Management API are in the front one. Everything else is in the backend, which can't be reached from the internet.

[![Shortas on AWS: visitors and customers enter through load balancers and CloudFront, the front VPC reaches the backend VPC over seven PrivateLink ports, and clicks flow through Kinesis to ClickHouse](../images/aws.svg)](../images/aws.svg)

The numbers follow a click: the redirect (1), its way through Kinesis to ClickHouse (2 to 4), and the statistics in the dashboard (5).

There are two environments: `dev`, with one of everything, and `prod`, with copies in several zones except for ClickHouse. [Its README](../../infra/aws/terraform/README.md) has the steps to create one, release to it and delete it. Every service's settings are in [AWS settings](aws-settings.md), and what to do about an alarm in the [runbook](aws-runbook.md).

## AI assistants

Customers can use Shortas from Claude, Cursor, VS Code and other assistants through the MCP server at `https://<API host>/mcp`.

| Target | State |
|---|---|
| Local | it is on |
| Hetzner, both | it is on, unless `MCP_ENABLED=false` is set: see [Remote MCP server](../../infra/hetzner/README.md#remote-mcp-server), or [for one server](../../infra/hetzner-budget/README.md#remote-mcp-server) |
| AWS | leave it off: assistants can't register with Cognito yet |

If you write your own configuration:

| Environment variable of the Management API | Value |
|---|---|
| `APP__MCP__ENABLED` | `true` |
| `APP__MCP__RESOURCE_URL` | the public address of `/mcp`. Without it, the API doesn't start. |

`mcp.scopes` in the config file names the scope that assistants ask for. It must be one that Keycloak lets them have.

A proxy in front must pass `/mcp` and `/.well-known/oauth-protected-resource` to the API. `mcp.allowed_hosts` in the config file limits the accepted host names; by default it is the host of the address above.

A customer also needs a plan that includes AI assistants. Pro and Agency do and Free doesn't; an administrator can change that [per plan or per person](admin-panel.md#plans).

## Paid plans

Pro and Agency are sold through [Polar](https://polar.sh), and only once Polar is configured. Without it, administrators set everyone's plan. The variables and the webhook are described in [Billing](../../api/README.md#billing).

Polar's sandbox and production are separate, so do this in each:

1. Create two monthly products in EUR: **Pro** at 9 and **Agency** at 49. Set their visibility to public, or customers can't change to them. Leave the free trial off: Shortas doesn't mention one, and Polar may start a trial without asking for a card. Put their IDs in the configuration.
2. In **Settings → Customer Portal**, keep **Enable subscription plan changes** on. A customer moves between Pro and Agency there.
3. In **Settings → Subscriptions**, set **Proration** to **Prorate upgrades, schedule downgrades**. An upgrade is then charged at once for the rest of the month, and a downgrade waits for the renewal. The landing page and the customer guide promise this.

What a customer pays is set in Polar. The price in the admin panel is only shown.

## Terms and policies

The Terms, the privacy policy, the cookie policy and the data processing agreement are pages of the landing site, written in `ui/landing/legal`. Users accept the Terms, which include the agreement, in the dashboard. Until then the API and AI assistants refuse them. Their links keep redirecting.

All of this is off until you turn it on.

### Publish the policies

1. Fill in `ui/landing/legal/company.json` with the registered company, and remove `template`.
2. Have a lawyer review the four texts. They are drafts, and `[TODO: ...]` marks what has to be decided. Replace each mark.
3. In each file, set `version` to the date from which it applies, such as `2027-01-15`, and set `published: true`. The build fails if something is still a template.
4. Release the landing site, and open `/terms/`, `/privacy/`, `/cookies/` and `/dpa/`.
5. Turn on the links in the dashboard and the guide:

| Target | Setting |
|---|---|
| AWS | `policies_published = true` in the platform's `terraform.tfvars`, then apply the platform and release the dashboard and the guide |
| Hetzner, both | `REACT_APP_LANDING_URL=https://<landing host>` in `.env`, then redeploy |
| Local | `REACT_APP_LANDING_URL=http://localhost:3002` |

### Try it before publishing

A test server can show the drafts. Each page then says that it is a draft, and search engines are told not to list it. On the budget Hetzner server, set these in `.env` and run `docker compose up -d`:

```bash
LEGAL_DRAFTS=true
REACT_APP_LANDING_URL=https://<landing host>
TERMS_VERSION=2027-01-15                   # any date
REACT_APP_GA_MEASUREMENT_ID=G-TEST000000   # made up: shows the cookie banner
```

The local stack always shows the drafts. AWS and the setup with four servers never do. Don't use this where real customers sign up: they would accept Terms that don't apply.

### Ask users to accept

Do this only once the Terms are published, because the dashboard links to them. The version must be the `version` in `terms.md`: compare it with the date on `/terms/`.

| Target | Setting |
|---|---|
| AWS | `terms_version = "2027-01-15"` in the platform's `terraform.tfvars`, then apply the platform and the services |
| Hetzner, both | `TERMS_VERSION=2027-01-15` in `.env`, then redeploy the API. With four servers, do it on both app nodes |
| Local | `TERMS_VERSION=2027-01-15` |

Users are asked at their next request, also in open tabs. To stop asking, empty the setting. What was accepted stays recorded.

### Release a new version of the Terms

For a correction that changes nothing for users, change the text, set `updated: <date>`, and release the landing site. The page then says when it was corrected. Nobody is asked again.

For anything else:

1. Copy `terms.md` to `legal/terms/<its version>.md`, so the old text stays available. In the copy, replace each `{{company...}}` with what `company.json` says now: the old text must not change with the company.
2. Change `terms.md` and give it a new `version`, without `updated`. Release the landing site.
3. Set the new version as above. Everyone is asked again, and told that the Terms have changed.

## Analytics

The landing page can count visits with Google Analytics. It asks each visitor first, and contacts Google only after they accept. The dashboard, the guide and the policy pages never do. Without a measurement ID there is no banner and nothing is counted.

1. [Publish the policies](#publish-the-policies). The privacy and cookie policies already describe Google Analytics.
2. In [Google Analytics](https://analytics.google.com), create a property and a web data stream for the landing page's address. Accept Google's data processing terms in the account settings.
3. In the property, use these settings. The policies promise the first two:

   | Setting | Value |
   |---|---|
   | Data retention for events and users | 2 months, and don't reset it on new activity |
   | Google signals, and links to Google Ads | off |
   | Enhanced measurement: outbound clicks | off, because the page counts its buttons itself |

4. Set the measurement ID of the stream, which looks like `G-XXXXXXXXXX`. That template itself counts as empty:

   | Target | Setting |
   |---|---|
   | AWS | `ga_measurement_id` in the platform's `terraform.tfvars`, then apply the platform and release the landing site |
   | Hetzner, both | `REACT_APP_GA_MEASUREMENT_ID` in `.env`, then redeploy the landing page |
   | Local | `REACT_APP_GA_MEASUREMENT_ID`, for example the made-up `G-TEST000000` to see the banner |

5. Open the landing page in a private window and accept. In the browser's tools, `_ga` and `_ga_…` must belong to the landing page's own host and last no longer than 6 months. Then choose **Cookie settings** in the footer and reject: both must be gone.

The events are `start_free`, with the `place` of the button, and `select_plan`, with the `plan`. To see these two in reports, register them as custom dimensions. Many visitors reject, so compare sources with each other and take the number of sign-ups from the database.

To turn analytics off, empty the ID. If the purpose or the recipients change, raise `VERSION` in `ui/landing/src/consent/consent.ts` and update the policies: everyone is asked again.

## Before going live

### Certificates

Cert Bot starts with Let's Encrypt's staging service, whose certificates browsers reject. Once it gets certificates, switch to `https://acme-v02.api.letsencrypt.org/directory`:

| Target | Where |
|---|---|
| Hetzner budget | `ACME_DIRECTORY_URL` in `.env` |
| Hetzner | `CERTBOT__ACME__DIRECTORY_URL` under `cert-bot` in `docker-compose.app.yml` |
| AWS | nothing to do: `prod` uses the real service, `dev` the staging one |

### The secret for domains' TXT records

The value a customer puts in DNS is computed from `APP__DOMAIN_VERIFIER__TXT_SECRET`. **Never change it:** domains added later would need a new record, also those that were removed and are added again. Without it, the Management API doesn't start.

| Target | Where |
|---|---|
| Hetzner, both | `DOMAIN_TXT_SECRET`. Create it once with `openssl rand -hex 24`. With two app nodes, use the same on both. |
| AWS | Terraform creates it and refuses to delete it |

### Verified email addresses

Someone who signs up with another person's email address gets that person's TXT value. They could then claim a domain which that person has removed from Shortas while its record is still in DNS. So let only people with a verified address sign in: on Hetzner, turn on **Verify email** in the login settings of the Keycloak realm.

### Email

Set up a real mail service. `EMAIL_PROVIDER` is `smtp` or `ses`; with anything else, the Management API and Notification Worker don't start. For [Resend](https://resend.com) on Hetzner:

1. [Add your domain](https://resend.com/docs/add-a-domain) in Resend, create the DNS records it shows and wait until it is verified. If you verify a subdomain, the sender address must be on that subdomain.
2. [Create an API key](https://resend.com/docs/create-an-api-key) with "Sending access", limited to that domain.
3. Set these in `.env`. With four servers, do it on both app nodes and on the platform node, whose Keycloak needs all but `EMAIL_PROVIDER`. If port 587 is blocked, use 2587:

   ```bash
   EMAIL_PROVIDER=smtp
   SMTP_HOST=smtp.resend.com
   SMTP_PORT=587
   SMTP_USERNAME=resend
   SMTP_PASSWORD=<API key>
   EMAIL_FROM_ADDRESS=no-reply@yourdomain.com
   ```
4. Redeploy. Invitations and Keycloak's emails for new passwords both go this way.

### Safe Browsing

Use your own Google Safe Browsing API key, `GSB_API_KEY`. Without a valid one, links aren't checked, and Route Verifier logs an error in every round.

### Administrators

Give at least one person [access to the admin panel](admin-panel.md#give-someone-access).
