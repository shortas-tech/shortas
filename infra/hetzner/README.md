# Hetzner deployment

A four-node layout with a redundant app tier, about €220–250 a month. It is the same Docker Compose stack as local, split across hosts on a private network. There is no Kubernetes and no Terraform. For a single-VM version, see [`../hetzner-budget`](../hetzner-budget).

[![Shortas on Hetzner: two load balancers lead to two app nodes, DNS leads to the platform node, and all of them use the databases on the data node](../../docs/images/hetzner.svg)](../../docs/images/hetzner.svg)

ClickHouse's cold data and its backups each have a private bucket of their own.

**Singletons.** Click Tracker, Click Aggregator and Conversion Attributor use named Fluvio consumers on single-partition topics, and two copies would double-process or lose offsets. Two copies of Cert Bot would race on issuance and burn through ACME rate limits. Everything else is stateless or a RabbitMQ competing consumer, so it is safe to run on both app nodes.

## One-time setup in the Hetzner console

1. **Private network**, e.g. `10.0.0.0/16`. Attach all four servers and note their private IPs.
2. **Servers**: data-node CCX23, platform-node CX43, app-node-1 and app-node-2 CPX32. Install Docker on each:

   ```bash
   curl -fsSL https://get.docker.com | sh
   ```

3. **Volume** (e.g. 300 GB) on the data node, mounted at e.g. `/mnt/shortas-data`. The compose file uses named Docker volumes. Either move Docker's data-root onto the volume, or bind-mount the stateful volumes in `docker-compose.data.yml` under it.
4. **Object Storage**, in the same region:
   - a bucket for route images and its credentials (`S3_*` in `.env.app`);
   - a **private** bucket for ClickHouse's cold data, ideally with credentials that reach only that bucket (`CH_COLD_*` in `.env.data`). Raw clicks hold visitor IPs, so never point this at the route-images bucket, which is public.
   - a second **private** bucket for ClickHouse backups (`CH_BACKUP_*` in `.env.data`), so losing one bucket never loses both the cold data and its backup.
5. **Load balancers** (two LB11, TCP passthrough, targets are both app nodes on their private IPs):
   - **click**: 443→4433 and 80→5800, TCP health check on 5800, and *Proxy protocol* on for both. Click Router needs [matching settings](#client-addresses).
   - **app**: 443→443 and 80→80, health check on 80. Caddy terminates TLS behind it.
6. **Firewalls**: data and platform nodes allow only SSH from your admin IP. App nodes allow SSH from your admin IP, plus 80 and 443 from the load balancers.
7. **DNS**:
   - short-link domains, and the target name for customers' domains → LB click
   - apex, `dashboard.`, `admin.`, `docs.` and `api.` → LB app
   - `auth.` and `grafana.` → the platform node's public IP

   Put LB click's IP (comma-separated if there are several) in `DOMAIN_ALLOWED_IPV4` in `.env` on **both** app nodes. Domain Verifier accepts custom domains that point there, and `deploy.sh app` refuses to run without it.

   **Target name.** Customers point their domains at a name, not at the address, so the address can change without them. Set `DOMAIN_TARGET_NAME` to it, and the dashboard shows it for a CNAME record.

   - Choose a name under a domain you will keep, such as `links.yourdomain.com`, and do it before the first customer adds a domain. It has to exist for as long as anyone uses it.
   - Give its records a short lifetime, such as 300 seconds.
   - Don't put a CAA record on it, or allow `letsencrypt.org` there: it also applies to every domain that points at it.
   - All its addresses must be in `DOMAIN_ALLOWED_IPV4`. If it has an AAAA record and `DOMAIN_ALLOWED_IPV6` isn't empty, that address must be in there.
   - **To change the address:** add the new one to the allowed list and deploy, change the record, and remove the old address once the checks have run with the new one. Domains with an A record of their own must be changed by their owners first.

## Deploy

Every node needs a full checkout, because the compose files reference sibling paths. Every node also needs access to the GHCR images: make the packages public, or run `docker login ghcr.io` with a token that has `read:packages`.

```bash
git clone https://github.com/shortas-tech/shortas.git
cd shortas/infra/hetzner
cp .env.<role>.example .env              # data | platform | app
./deploy.sh <data|platform|app>          # app-node-2 too
./deploy.sh app --singleton              # app-node-1 only
```

Deploy in this order: the data node, then the platform node, then both app nodes. To upgrade, run `git pull`, bump `IMAGE_TAG` if you pin it, and re-run `./deploy.sh app` on one app node at a time. The load balancer drains the node being updated.

To deploy or roll back one service alone, name it after the flags. Only that service is pulled and recreated:

```bash
./deploy.sh app --singleton conversion-attributor   # app-node-1
```

`CONVERSION_ATTRIBUTOR_TAG` in `.env` pins Conversion Attributor's image without changing `IMAGE_TAG`.

### Conversion Attributor

Conversion Attributor matches conversion events to clicks. It runs apart from Click Aggregator, so either can crash, restart or be deployed without stopping the other. Its metrics are on `app-node-1:9095`. It exits when any of its parts stops, and Docker restarts it.

When moving to the version where Click Aggregator no longer attributes conversions, bump `IMAGE_TAG` and keep this order on app-node-1. Naming a service recreates only that one, so the other keeps running its current image:

1. `./deploy.sh app --singleton conversion-attributor`, then check in Prometheus that `conversion_records_total` from `conversion-attributor` is rising. Both services attribute for a while, which is harmless: storing an event again changes nothing.
2. `./deploy.sh app --singleton click-aggregator`, then check that click totals keep rising.

To roll back after step 2, set `IMAGE_TAG` back, run `./deploy.sh app --singleton click-aggregator`, then `docker stop shortas-conversion-attributor`.

### Click delivery

Click Tracker and Click Aggregator commit their stream position only after a batch is published or stored, and finish their current batch when stopped. Their metrics are on `app-node-1:9093` and `app-node-1:9090`. Prometheus alerts aren't set up; watch `clicks_dropped_total`, `tracker_publish_retries_total` and `aggregator_insert_retries_total` for anything above zero.

When moving to this version, bump `IMAGE_TAG` and deploy in this order:

1. On app-node-1, `./deploy.sh app --singleton click-aggregator`. Then check that `aggregator_clicks_processed_total` is rising.
2. On app-node-1, `./deploy.sh app --singleton click-tracker`. Then check that `tracker_clicks_total{outcome="published"}` is rising.
3. `./deploy.sh app` on each app node in turn, which updates Click Router.

Each reader continues from the position its consumer committed before, and topics and tables are unchanged. To roll back one service, set `IMAGE_TAG` back and redeploy only that service.

### Client addresses

Click Router takes each click's address, and so its country, from the connection. Here every visitor connects through the **click** load balancer, so without the settings below all clicks are recorded from the load balancer's address.

The load balancer can name the visitor with the PROXY protocol. Turn it on in both places, one right after the other:

1. In `docker-compose.app.yml`, under `click-router`, then `./deploy.sh app click-router` on both app nodes:

   ```yaml
   APP__NETWORK__PROXY_PROTOCOL: "true"
   APP__NETWORK__TRUSTED_PROXIES: "10.0.0.7"   # the private IP of the click load balancer
   ```

2. In the Hetzner console, on both services of the **click** load balancer (443 and 80): *Proxy protocol*. Leave it off on the **app** load balancer, because Caddy doesn't expect it.

- **While only one side has it on, no short link opens.** `click_router_proxy_headers_total{result="missing"}` on port 9092 rises when it is off in the load balancer. When it is off in Click Router, visitors get a 400 or a failed TLS connection.
- **Use a TCP health check** on port 5800. An HTTP check works only if the load balancer sends the header with it too.
- **List only the load balancer's address, not the whole network.** Anything else on the list must send the header as well.
- **Never list a load balancer that passes on TCP while the PROXY protocol is off.** Visitors could then choose their own address with an `X-Forwarded-For` header.

If you put a proxy in front that works on HTTP instead (Caddy, Cloudflare), leave the PROXY protocol off and list its networks in `APP__NETWORK__TRUSTED_PROXIES`, separated by commas. Click Router then believes the `X-Forwarded-For` they send, and nobody else's.

## ClickHouse

- **Version:** pinned to an LTS patch tag in `docker-compose.data.yml`. Upgrade deliberately, one LTS at a time, after a backup.
- **Storage** (`clickhouse/storage.xml.template`, rendered at start):
  - new data goes to the data node's volume
  - raw clicks older than 30 days move to the cold bucket, read through a 10 GiB cache on the volume
  - clicks are deleted after 6 months, a week at a time
  - the aggregated stats and conversion tables stay on the volume
- **Metadata stays on the volume.** The cold bucket on its own can't be read back, because the metadata that maps it to tables lives on the volume. Losing the volume means restoring from backup (see Backups).
- **Size the volume for the whole database, not 30 days.** A restore writes every part to the volume before old data moves back to the bucket.
- **Memory:** ClickHouse is capped at 4 GiB (`CLICKHOUSE_MAX_MEMORY_BYTES`), with the container limited to 5 GiB, because it shares the node with the other databases. `redirect/clickhouse/config.d/tuning.xml` holds the caches and system-log settings shared by every environment.
- **Network:** only the HTTP port (8123) is published, and only on `DATA_NODE_IP`, the data node's private address. The native port isn't published.

### Databases from before January 2027

The tables changed, and an older `shortas` database can't be updated. The migrations stop and say that it has the old layout. Replace it with an empty one. **Every click, statistic and conversion in it is lost.** Accounts, links and domains aren't affected.

First stop `click-aggregator` and `conversion-attributor` on the app nodes, and start them again afterwards. On the data node:

```bash
docker compose -f docker-compose.data.yml --env-file .env.data exec clickhouse clickhouse-client --password "$CLICKHOUSE_PASSWORD" --query "DROP DATABASE shortas SYNC"
docker compose -f docker-compose.data.yml --env-file .env.data up -d
docker compose -f docker-compose.data.yml --env-file .env.data run --rm -e BACKUP_FULL=1 clickhouse-backup bash /scripts/backup_clickhouse.sh
```

### ClickHouse backups

The `clickhouse-backup` service backs up the `shortas` database to its own Object Storage bucket every night at 02:30 UTC, using ClickHouse's own `BACKUP` (`redirect/click-aggregator-api/scripts/backup_clickhouse.sh`):

- **Weekly chains.** Sunday's run makes a full backup under `clickhouse/<YYYYMMDD>/full`. Other nights add a small incremental (`incr-<time>`) on top of the newest backup in that chain.
- **2 chains are kept,** so you can go back one to two weeks, or a day less after a failed Sunday. Older chains are deleted whole, because an incremental is useless without the backups before it. Don't keep more: the privacy policy promises that deleted data is gone from backups after 14 days.
- **Old chains are only deleted after a successful backup.** If backups keep failing, deleted data stays in them for longer, so look at the logs regularly.
- **Moves pause during the backup.** Moving data to the cold volume could otherwise remove a part the backup is still reading. The script always starts moves again, even when the backup fails.
- **Settings** (`CH_BACKUP_*` in the env file): `CH_BACKUP_ENDPOINT`, `CH_BACKUP_BUCKET`, `CH_BACKUP_ACCESS_KEY`, `CH_BACKUP_SECRET_KEY`. Use a private bucket with keys that reach only it. ClickHouse shows the secret key as `[HIDDEN]` in its logs, except in a query it can't parse, which `system.query_log` keeps for 7 days.
- **Logs:** `docker compose -f docker-compose.data.yml --env-file .env.data logs clickhouse-backup`.

Run a backup now (`BACKUP_FULL=1` starts a new chain):

```bash
docker compose -f docker-compose.data.yml --env-file .env.data run --rm clickhouse-backup bash /scripts/backup_clickhouse.sh
docker compose -f docker-compose.data.yml --env-file .env.data run --rm -e BACKUP_FULL=1 clickhouse-backup bash /scripts/backup_clickhouse.sh
```

**Restore check, after each Sunday full.** Restore the newest backup into `shortas_restore_check` next to the live database. The check then compares the row counts of every table, which match apart from clicks that arrived after the backup. Drop the copy afterwards, and leave room on the disk for it while it exists:

```bash
docker compose -f docker-compose.data.yml --env-file .env.data run --rm clickhouse-backup bash /scripts/restore_clickhouse.sh
docker compose -f docker-compose.data.yml --env-file .env.data run --rm clickhouse-backup bash /scripts/restore_clickhouse.sh 20261213/full   # a given backup
docker compose -f docker-compose.data.yml --env-file .env.data exec clickhouse clickhouse-client --password "$CLICKHOUSE_PASSWORD" \
  --query "DROP DATABASE shortas_restore_check SYNC"
```

**Replacing a lost database:** start the stack with an empty ClickHouse volume, stop the services that write clicks (`click-aggregator`, `conversion-attributor`), then restore into `shortas` itself:

```bash
docker compose -f docker-compose.data.yml --env-file .env.data exec clickhouse clickhouse-client --password "$CLICKHOUSE_PASSWORD" --query "DROP DATABASE shortas SYNC"
docker compose -f docker-compose.data.yml --env-file .env.data run --rm -e RESTORE_DATABASE=shortas clickhouse-backup bash /scripts/restore_clickhouse.sh
```

Every restored part lands on the local volume first; data older than 30 days moves back to the cold volume afterwards.

## Before going live

- Replace every `changeme-*` with `openssl rand -hex 24`. A shared secret must have the same value in every node's `.env`.
- Keep `DOMAIN_TXT_SECRET` (`.env.app`, same on both app nodes) the same across redeploys. Custom domains' TXT records are derived from it, so changing it means users must update DNS when they re-add a domain.
- Put your own Google Safe Browsing key in `.env.data`'s `GSB_API_KEY`.
- Cert Bot uses the Let's Encrypt **staging** directory. Once issuance works, set `CERTBOT__ACME__DIRECTORY_URL` on the `cert-bot` container (or change `workers/cert-bot/config/production.toml` and rebuild).
- Configure real SMTP or SES credentials (`EMAIL_*`, `SMTP_*` in `.env.app`).

`keycloak-realm-setup` runs on the platform node at every start. It points the dashboard's redirect URIs at `DASHBOARD_HOSTNAME`, deletes the dev `testuser`, sets up sign-in for MCP clients (see below), and switches the admin console of both the master realm and the Shortas realm to the Shortas admin theme. The same script makes the account console's user menu show the email instead of the first and last name (`infra/custom/keycloak/theme-setup.sh`). Check its logs if login fails.

## Remote MCP server

Customers can connect Claude.ai, Claude Desktop, Cursor and other MCP clients to `https://$API_HOSTNAME/mcp` and sign in with their Shortas account. It is on, unless `MCP_ENABLED=false` is in `.env.app` on every app node.

If your settings are older, change `MCP_ENABLED` to `true` there and run `docker compose -f docker-compose.app.yml up -d api`.

To check it: `curl https://$API_HOSTNAME/.well-known/oauth-protected-resource` returns JSON whose `authorization_servers` is `https://$KEYCLOAK_HOSTNAME/realms/$KEYCLOAK_REALM`, and `curl -i -X POST https://$API_HOSTNAME/mcp` returns `401` with a `WWW-Authenticate: Bearer resource_metadata=...` header.

Caddy already sends every path on the API host to the API, so no proxy change is needed.

MCP clients register themselves with Keycloak. `keycloak-realm-setup` runs `infra/custom/keycloak/mcp-setup.sh` on every start, which sets the realm up for that:

- it removes the anonymous "Trusted Hosts" registration policy, which refuses every registration from outside the server;
- the client policy `mcp-dcr` lets only public clients register, with PKCE, consent, and https, loopback or app-scheme redirect URIs;
- the realm default client scope `shortas-mcp` adds `aud=shortas-api` to their tokens and the consent text "Read and change your Shortas links and see their analytics".

The script owns the realm's client policies and profiles, and replaces them on each run. Check `docker compose -f docker-compose.platform.yml logs keycloak-realm-setup` for lines starting with `mcp:`. Registered clients show up under **Clients** in the Keycloak admin console with generated IDs. Delete one there to cut a client off; customers can revoke their own grants in the account console under **Applications**.

## Backups

- Turn on Hetzner automated backups for the data and platform nodes. App nodes are stateless.
- ClickHouse also backs itself up every night to its own bucket (see [ClickHouse backups](#clickhouse-backups)). A server backup doesn't cover the cold bucket, so the ClickHouse backup is the one to restore from.
- Schedule snapshots of the data node's volume.
- Databases aren't replicated. Test a restore before you need one.
