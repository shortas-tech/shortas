---
title: Deployment
permalink: /deployment/
---

# Deployment

Shortas runs as a set of Docker containers. There are four ways to run it, from a laptop to a highly available cloud setup. The same service images are used everywhere; what changes is how many hosts there are and who runs the databases.

| Target | Hosts | Databases | HA | Rough cost | Runbook |
|---|---|---|---|---|---|
| Local | 1 (your machine) | in containers | no | free | [Getting Started](/getting-started/) |
| Hetzner budget | 1 VM | in containers | no | ~€20 / month | [`infra/hetzner-budget`][hb] |
| Hetzner | 4 VMs + 2 load balancers | in containers on a data node | app tier | ~€220–250 / month | [`infra/hetzner`][h] |
| AWS | ECS Fargate | managed, except ClickHouse on EC2 | yes (prod), except analytics | see the [runbook][aws] | [`infra/aws/terraform`][aws] |

[hb]: https://github.com/FlyingCow/shortas/tree/main/infra/hetzner-budget
[h]: https://github.com/FlyingCow/shortas/tree/main/infra/hetzner
[aws]: https://github.com/FlyingCow/shortas/tree/main/infra/aws/terraform

## Hetzner budget

Everything runs on one CX43 VM (8 vCPU, 16 GB) with Docker Compose, using prebuilt images from GHCR. Caddy handles TLS for the dashboard and API. Click Router terminates TLS for short-link domains on a second IP. This is good for demos and low traffic. When the VM is down, everything is down.

## Hetzner

The same compose services are split across four hosts on a private network:

- **Two app nodes** behind load balancers run the stateless services.
- **A platform node** runs Keycloak and monitoring.
- **A data node** with an attached volume runs every database.

Workers that must run only once (Click Tracker, Click Aggregator, Cert Bot) run on the first app node only. Moving up from the budget tier means adding nodes, not changing the setup.

## Admin panel

System administrators use a separate web app, served at `ADMIN_HOSTNAME` on both Hetzner targets, at `https://admin.<domain>` on AWS and at `http://localhost:3003` locally. It needs the `admin` realm role in Keycloak, or membership of the Cognito group `admin` on AWS. The [admin panel](/deployment/admin-panel/) page covers setting it up and granting access.

## AWS

Terraform creates two networks for each environment. Click Router, the `pages` service and the Management API are in the front network. Everything else is in the backend network, which can't be reached from the internet. The front reaches the backend only through AWS PrivateLink, on seven ports.

[![Shortas on AWS: visitors and customers enter through load balancers and CloudFront, the front VPC reaches the backend VPC over seven PrivateLink ports, and clicks flow through Kinesis to ClickHouse](/deployment/aws-architecture.svg){: style="width: 100%; height: auto"}](/deployment/aws-architecture.svg)

The numbers follow a click: the redirect (1), its way through Kinesis to ClickHouse (2 to 4), and the statistics in the dashboard (5).

- **Click Router** has fixed public addresses and handles TLS itself, so custom domains work as on Hetzner.
- **The Management API** is behind a separate load balancer with a web application firewall.
- **The dashboard, admin panel and landing page** are static files on S3 and CloudFront.
- **Data stores:** DynamoDB replaces MongoDB, Kinesis replaces Fluvio, and Cognito replaces Keycloak. ClickHouse runs on one EC2 instance.

There are two environments. `dev` has single instances. `prod` has replicas in several zones, except for ClickHouse. The [runbook][aws] has the steps, the network rules and the operating notes.

Sign-in goes through Cognito. Terraform sets it up for every part of the service:

- **Dashboard:** `REACT_APP_AUTH_PROVIDER=cognito` and the user pool, app client and login domain.
- **Admin panel:** the same settings, with its own app client.
- **API:** `APP__JWT__PROVIDER=cognito`. The API accepts access tokens issued to the dashboard and admin panel clients (`APP__JWT__ALLOWED_CLIENTS`), takes roles from Cognito groups, and reads users' email and name from the user pool's userinfo endpoint (`APP__JWT__USERINFO_URL`), because Cognito access tokens carry neither.

Keycloak environments need none of these settings: the provider defaults to Keycloak.

Services run with `APP_RUN_MODE=aws` and get everything that differs between environments from environment variables. [AWS settings](/deployment/aws-settings/) lists them for every service. What to do when an alarm goes off is in the [AWS runbook](/deployment/aws-runbook/).

## Remote MCP server

The Management API can serve a remote [MCP](https://modelcontextprotocol.io) server at `https://<api-host>/mcp`, so customers can use Shortas from Claude, Cursor, VS Code and other assistants. Customer setup is in [Use Shortas from AI assistants](/api/mcp). It is off by default.

| Setting | Environment variable | Meaning |
|---|---|---|
| `mcp.enabled` | `APP__MCP__ENABLED` | Serve `/mcp` and its OAuth metadata. Default `false`; on Hetzner, set `MCP_ENABLED=true` in the env file |
| `mcp.resource_url` | `APP__MCP__RESOURCE_URL` | The public URL of `/mcp`, as clients reach it. Required when enabled; the API refuses to start without it |
| `mcp.allowed_hosts` | (config file only) | `Host` values accepted on `/mcp`, such as `["api.example.com"]`. Defaults to the host of `resource_url` |

Clients sign customers in through Keycloak, using the same access tokens as the dashboard (audience `shortas-api`), and register themselves there. `infra/custom/keycloak/mcp-setup.sh` sets the realm up for that: it allows anonymous registration only of public clients with PKCE, consent and safe redirect URIs, and adds the `shortas-mcp` scope that puts `shortas-api` in their tokens and the consent text on screen. The realm setup container runs it on every start, locally and on both Hetzner targets. The [Hetzner][h] and [Hetzner budget][hb] runbooks have the steps to turn it on and check it.

Using the tools needs the `mcp` entitlement on the customer's own plan: on for Pro, off for Free. Admins can change it per plan or grant it to one user (see [Plans](/api/#plans)).

The reverse proxy must pass `/mcp` and `/.well-known/oauth-protected-resource` on the API host to the API; the Caddy configs already proxy the whole host. Tool calls are logged with the span `mcp_tool` (tool, user, workspace, outcome, duration) and share the API's per-user rate limit.

On AWS, sign-in uses Cognito, which these clients cannot register with yet; leave MCP off there.

## Before going live

These apply to every target:

- **Certificates**: Cert Bot defaults to the Let's Encrypt *staging* directory. Once issuance works, switch to production with `CERTBOT__ACME__DIRECTORY_URL` (or `directory_url` in `workers/cert-bot/config/production.toml`).
- **Domain TXT secret**: custom domains' TXT challenge values are derived from the domain name, the owner's email and this secret, so it must stay the same across redeploys, including ones that start from empty databases. Change it and every domain added afterwards needs a new TXT record. The Management API refuses to start without it.
  - Hetzner (both tiers): generate it once, `echo "DOMAIN_TXT_SECRET=$(openssl rand -hex 24)" >> .env`, and keep that file. On the HA tier use the same value on both app nodes.
  - AWS: Terraform generates it in the `shortas/<env>/api` secret. Don't taint or replace `random_password.domain_txt_secret`.
  - Local: `api/config/development.toml` sets a development value; nothing to do.
- **Verified email for custom domains**: anyone who signs up with another person's email gets that person's TXT value, and can claim a domain they removed while its TXT record is still in DNS. Before opening sign-up to others, require a verified email to add a domain (the `email_verified` token claim) or enable email verification in Keycloak.
- **Email**: configure real SMTP or SES credentials. MailHog exists only in the local stack. `EMAIL_PROVIDER` must be `smtp` or `ses`; the Management API and Notification Worker refuse to start with anything else. To use [Resend](https://resend.com) on Hetzner:
  1. [Add your domain](https://resend.com/docs/add-a-domain) in Resend, create the DNS records it shows and wait until it is verified. If you verify a subdomain, the sender address must be on that subdomain.
  2. [Create an API key](https://resend.com/docs/create-an-api-key) with "Sending access", limited to that domain.
  3. Set these in `.env`, or in both `.env.app` and `.env.platform` on the HA tier, where Keycloak reads the second file (it has no `EMAIL_PROVIDER`). If port 587 is blocked, use 2587:

     ```bash
     EMAIL_PROVIDER=smtp
     SMTP_HOST=smtp.resend.com
     SMTP_PORT=587
     SMTP_USERNAME=resend
     SMTP_PASSWORD=<API key>
     EMAIL_FROM_ADDRESS=no-reply@yourdomain.com
     ```
  4. Redeploy. Invitations and Keycloak's password reset emails both go through Resend.

  Resend's free plan allows 100 emails a day and 3,000 a month, shared by both kinds of email.
- **Safe Browsing**: use your own Google Safe Browsing API key.
- **Notification templates**: the deploy syncs `workers/notification-templates/` to object storage. On AWS, every release does this.
