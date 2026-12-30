# Hetzner budget deployment

The whole stack on one Hetzner VM for about €20 a month, suitable for a demo or low traffic. There is no redundancy: if the VM goes down, everything is down. For the multi-node layout, see [`../hetzner`](../hetzner). It uses the same images and the same env var names, so moving up means adding nodes.

| Item | Spec | Price / month (excl. VAT) |
|---|---|---|
| Server | CX43: 8 vCPU, 16 GB, 160 GB NVMe | ~€16 |
| Automated backups | 20% of server price | ~€3 |

16 GB is the practical minimum. The databases plus Keycloak idle at 6–10 GB. A CX33 (8 GB) can work if you leave monitoring off.

Compared with the local stack, this tier:

- pulls prebuilt images from GHCR instead of building them on the box;
- runs one Postgres for both the API and Keycloak (`postgres-init/`);
- keeps object storage on the box (RustFS behind `minio-nginx`);
- keeps all ClickHouse data on the VM's disk: its `tiered` policy has two local volumes, and it does not use RustFS;
- drops Vault, Mongo Express and MailHog;
- puts Prometheus, Grafana and Loki behind the `observability` profile, off by default.

## 1. Account and SSH key

Sign up at console.hetzner.com, then add your public key under **Security → SSH Keys**:

```bash
ls ~/.ssh/id_ed25519.pub 2>/dev/null || ssh-keygen -t ed25519 -C "your-email"
```

## 2. Server

**Servers → Add Server**: Ubuntu 24.04, **Shared vCPU → CX43**, and select your SSH key. Note the server's public IPv4. This is the *primary IP*.

## 3. Second IP for short links

Caddy serves the app's hostnames on ports 443 and 80. Click Router serves the short-link domains with its own TLS, so it needs a second IP.

1. **Floating IPs → Create Floating IP**: IPv4, same location, assigned to this server. This is `SHORTLINK_IP`.
2. After you SSH in (step 5), configure it on the interface:

   ```bash
   ip -4 addr show                       # find the interface name
   nano /etc/netplan/60-floating-ip.yaml
   ```

   ```yaml
   network:
     version: 2
     renderer: networkd
     ethernets:
       eth0:                 # the interface name from above
         addresses:
           - YOUR.FLOATING.IP.HERE/32
   ```

   ```bash
   sudo netplan apply        # briefly drops networking
   ip -4 addr show           # both IPs should be listed
   ```

Because clients connect to Click Router directly, it takes each click's address, and so its country, from the connection and ignores `X-Forwarded-For`. If you later put a proxy or CDN in front of the short-link IP, list its networks in `APP__NETWORK__TRUSTED_PROXIES` (comma-separated) on the `click-router` service. Otherwise every click is recorded from the proxy's address.

## 4. DNS

| Host | A record |
|---|---|
| `yourdomain.com`, `dashboard.`, `admin.`, `docs.`, `api.`, `auth.`, `images.` | primary IP |
| short-link domains, e.g. `shortas.space`, and the target name for customers' domains | Floating IP |

Set `DOMAIN_ALLOWED_IPV4` in `.env` to the Floating IP. Domain Verifier accepts a custom domain when one of its A records is in this comma-separated list, and the dashboard shows these IPs in its DNS instructions. `DOMAIN_ALLOWED_IPV6` works the same way and can stay empty.

**Target name.** Customers point their domains at a name, not at the address, so the address can change without them. Set `DOMAIN_TARGET_NAME` to it, and the dashboard shows it for a CNAME record.

- Choose a name under a domain you will keep, such as `links.yourdomain.com`, and do it before the first customer adds a domain. It has to exist for as long as anyone uses it.
- Give its records a short lifetime, such as 300 seconds.
- Don't put a CAA record on it, or allow `letsencrypt.org` there: it also applies to every domain that points at it.
- All its addresses must be in `DOMAIN_ALLOWED_IPV4`. If it has an AAAA record and `DOMAIN_ALLOWED_IPV6` isn't empty, that address must be in there.
- **To change the address:** add the new one to the allowed list and deploy, change the record, and remove the old address once the checks have run with the new one. Domains with an A record of their own must be changed by their owners first.

## 5. SSH in

```bash
ssh root@<server-ip>
```

If it asks for a password, no key was attached. Use the root password Hetzner emailed you, then add your key:

```bash
mkdir -p ~/.ssh && chmod 700 ~/.ssh
echo "PASTE_THE_KEY_LINE_HERE" >> ~/.ssh/authorized_keys
chmod 600 ~/.ssh/authorized_keys
```

If you see `REMOTE HOST IDENTIFICATION HAS CHANGED`, it's because Hetzner reuses IPs:

```bash
ssh-keygen -R <server-ip>
ssh root@<server-ip>
```

## 6. Docker and firewall

```bash
curl -fsSL https://get.docker.com | sh
```

In the Hetzner console, go to **Firewalls → Create Firewall**. Allow inbound TCP 22, 80 and 443, deny everything else, and attach the firewall to the server. It covers both IPs and keeps the database ports private.

## 7. Code and images

```bash
git clone https://github.com/shortas-tech/shortas.git
cd shortas/infra/hetzner-budget
```

GHCR packages (`ghcr.io/shortas-tech/shortas/*`) are private by default. Either make them public in GitHub's package settings, or run `docker login ghcr.io` with a token that has `read:packages`.

## 8. Secrets

```bash
cp .env.example .env
nano .env
```

Replace every `changeme-*` with output from `openssl rand -hex 24`. Create a private Hetzner Object Storage bucket for ClickHouse backups and put its endpoint, name and keys in `CH_BACKUP_*` (see [ClickHouse backups](#clickhouse-backups)). Then fill in the hostnames, `PRIMARY_IP`, `SHORTLINK_IP`, `DOMAIN_ALLOWED_IPV4`, SMTP settings, `ACME_ACCOUNT_EMAIL` and your own `GSB_API_KEY`. Keep `IMAGE_TAG=latest`.

`DOMAIN_TXT_SECRET` must stay the same across redeploys, including ones that start from empty databases. The TXT record a custom domain needs is derived from it, the domain name and the owner's email, so with the same secret a re-added domain keeps its record and DNS needs no change. Generate it once and keep it with your other secrets.

## 9. Launch

```bash
docker compose pull
docker compose up -d
docker compose ps
```

Some containers restart for a few minutes until Mongo, ClickHouse, Elasticsearch and NATS are ready. Monitoring is optional:

```bash
docker compose --profile observability up -d
```

## 10. First login

On every start, the one-shot `keycloak-realm-setup` container points the dashboard's redirect URIs at `DASHBOARD_HOSTNAME`, configures SMTP, deletes the dev `testuser`, and sets up sign-in for MCP clients (see [Remote MCP server](#remote-mcp-server)). Check `docker compose logs keycloak-realm-setup` if login fails.

- `https://auth.yourdomain.com`: Keycloak admin, using `KEYCLOAK_ADMIN_USER` / `KEYCLOAK_ADMIN_PASSWORD`
- `https://dashboard.yourdomain.com`: register an account (registration is open)

## Click stream

Clicks and conversions wait in NATS until they are stored. The services create its three streams. Each keeps up to 7 days or 5 GB, and a full stream deletes its oldest records, read or not. There is one NATS server, so losing this VM's disk loses the clicks that weren't stored yet.

NATS publishes no ports. This shows the streams and how many records they hold:

```bash
docker compose exec nats wget -qO- 'http://localhost:8222/jsz?streams=1'
```

## RabbitMQ

RabbitMQ 4 starts with a new, empty volume. When you update a server that still runs version 3, messages waiting in its queues aren't carried over. Check that they are empty first:

```bash
docker compose exec rabbitmq rabbitmqctl list_queues name messages
```

The old volume, whose name ends in `rabbitmq_data`, stays until you delete it.

## ClickHouse

- **Version:** pinned to an LTS patch tag in `docker-compose.yml`.
- **Storage** (`clickhouse/storage.xml`): data stays on this VM's disk. Raw clicks move to a second local directory after 30 days and are deleted after 6 months, a week at a time. The policy keeps the same `tiered` name and `cold` volume as the multi-node stack, so the same migrations run on both.
- **Memory:** ClickHouse is capped at 2 GiB (`CLICKHOUSE_MAX_MEMORY_BYTES`), with the container limited to 2.5 GiB, because everything else runs on this VM too. Caches and system-log settings are in `redirect/clickhouse/config.d/tuning.xml`.
- **Network:** ClickHouse publishes no ports. Reach it from inside the Docker network, as in [Test data](#test-data).

### Databases from before January 2027

The tables changed, and an older `shortas` database can't be updated. The migrations stop and say that it has the old layout. Replace it with an empty one. **Every click, statistic and conversion in it is lost.** Accounts, links and domains aren't affected.

```bash
docker compose stop click-aggregator conversion-attributor
docker compose exec clickhouse clickhouse-client --password "$CLICKHOUSE_PASSWORD" --query "DROP DATABASE shortas SYNC"
docker compose up -d
docker compose run --rm -e BACKUP_FULL=1 clickhouse-backup bash /scripts/backup_clickhouse.sh
```

### ClickHouse backups

The `clickhouse-backup` service backs up the `shortas` database every night at 02:30 UTC, using ClickHouse's own `BACKUP` (`redirect/click-aggregator-api/scripts/backup_clickhouse.sh`). It writes to a Hetzner Object Storage bucket, never this VM's RustFS, because a backup on the same server is lost together with it.

- **Weekly chains.** Sunday's run makes a full backup under `clickhouse/<YYYYMMDD>/full`. Other nights add a small incremental (`incr-<time>`) on top of the newest backup in that chain.
- **2 chains are kept,** so you can go back one to two weeks, or a day less after a failed Sunday. Older chains are deleted whole, because an incremental is useless without the backups before it. Don't keep more: the privacy policy promises that deleted data is gone from backups after 14 days.
- **Old chains are only deleted after a successful backup.** If backups keep failing, deleted data stays in them for longer, so look at the logs regularly.
- **Moves pause during the backup.** Moving data to the cold volume could otherwise remove a part the backup is still reading. The script always starts moves again, even when the backup fails.
- **Settings** (`CH_BACKUP_*` in the env file): `CH_BACKUP_ENDPOINT`, `CH_BACKUP_BUCKET`, `CH_BACKUP_ACCESS_KEY`, `CH_BACKUP_SECRET_KEY`. Use a private bucket with keys that reach only it. ClickHouse shows the secret key as `[HIDDEN]` in its logs, except in a query it can't parse, which `system.query_log` keeps for 7 days.
- **Logs:** `docker compose logs clickhouse-backup`.

Run a backup now (`BACKUP_FULL=1` starts a new chain):

```bash
docker compose run --rm clickhouse-backup bash /scripts/backup_clickhouse.sh
docker compose run --rm -e BACKUP_FULL=1 clickhouse-backup bash /scripts/backup_clickhouse.sh
```

**Restore check, after each Sunday full.** Restore the newest backup into `shortas_restore_check` next to the live database. The check then compares the row counts of every table, which match apart from clicks that arrived after the backup. Drop the copy afterwards, and leave room on the disk for it while it exists:

```bash
docker compose run --rm clickhouse-backup bash /scripts/restore_clickhouse.sh
docker compose run --rm clickhouse-backup bash /scripts/restore_clickhouse.sh 20261213/full   # a given backup
docker compose exec clickhouse clickhouse-client --password "$CLICKHOUSE_PASSWORD" \
  --query "DROP DATABASE shortas_restore_check SYNC"
```

**Replacing a lost database:** start the stack with an empty ClickHouse volume, stop the services that write clicks (`click-aggregator`, `conversion-attributor`), then restore into `shortas` itself:

```bash
docker compose exec clickhouse clickhouse-client --password "$CLICKHOUSE_PASSWORD" --query "DROP DATABASE shortas SYNC"
docker compose run --rm -e RESTORE_DATABASE=shortas clickhouse-backup bash /scripts/restore_clickhouse.sh
```

Every restored part lands on the local volume first; data older than 30 days moves back to the cold volume afterwards.

## Before going live

- Cert Bot uses the Let's Encrypt **staging** directory, whose certificates browsers reject. Once issuance works, set `ACME_DIRECTORY_URL=https://acme-v02.api.letsencrypt.org/directory` in `.env` and run `docker compose up -d cert-bot`. Cert Bot creates a production account by itself.
- Use your own Google Safe Browsing key and real SMTP credentials.

## Remote MCP server

Customers can connect Claude.ai, Claude Desktop, Cursor and other MCP clients to `https://$API_HOSTNAME/mcp` and sign in with their Shortas account. It is on, unless `MCP_ENABLED=false` is in `.env`.

If your settings are older, change `MCP_ENABLED` to `true` there and run `docker compose up -d api`.

To check it: `curl https://$API_HOSTNAME/.well-known/oauth-protected-resource` returns JSON whose `authorization_servers` is `https://$KEYCLOAK_HOSTNAME/realms/$KEYCLOAK_REALM`, and `curl -i -X POST https://$API_HOSTNAME/mcp` returns `401` with a `WWW-Authenticate: Bearer resource_metadata=...` header.

Caddy already sends every path on the API host to the API, so no proxy change is needed.

MCP clients register themselves with Keycloak. `keycloak-realm-setup` runs `infra/custom/keycloak/mcp-setup.sh` on every start, which sets the realm up for that:

- it removes the anonymous "Trusted Hosts" registration policy, which refuses every registration from outside the server;
- the client policy `mcp-dcr` lets only public clients register, with PKCE, consent, and https, loopback or app-scheme redirect URIs;
- the realm default client scope `shortas-mcp` adds `aud=shortas-api` to their tokens and the consent text "Read and change your Shortas links and see their analytics".

The script owns the realm's client policies and profiles, and replaces them on each run. Check `docker compose logs keycloak-realm-setup` for lines starting with `mcp:`. Registered clients show up under **Clients** in the Keycloak admin console with generated IDs. Delete one there to cut a client off; customers can revoke their own grants in the account console under **Applications**.

## Test data

### Demo analytics

The seed script needs a registered account, because `testuser` is deleted. Keycloak and ClickHouse aren't published to the host, so run it inside the Docker network:

```bash
cd ~/shortas/infra/hetzner-budget
export CH_PASS=$(grep -E '^CLICKHOUSE_PASSWORD=' .env | cut -d= -f2-)

docker run --rm --network shortas-net \
  -v "$(pwd)/../custom/seed-dashboard-data.py:/seed.py:ro" \
  python:3.12-alpine python3 /seed.py \
  --keycloak-url http://keycloak:8080 \
  --api-url http://api:8080 \
  --ch-url http://clickhouse:8123 \
  --ch-password "$CH_PASS" \
  --username your@email.com \
  --password yourpassword \
  --days 30
```

### Safe Browsing test URLs

To check that blocking works, point a route at this test URL, which is always on the threat list, and wait up to 10 minutes. The route should switch to `Blocked`.

```
http://testsafebrowsing.appspot.com/apiv4/ANY_PLATFORM/MALWARE/URL/
```

If nothing happens, look that URL up yourself. The `safe-browsing` image has no `curl`, so run it from the `route-verifier` container:

```bash
docker compose exec route-verifier curl -s -w '\n%{http_code}\n' \
  'http://shortas-safe-browsing:5000/gglsbl/v1/lookup/http%3A%2F%2Ftestsafebrowsing.appspot.com%2Fapiv4%2FANY_PLATFORM%2FMALWARE%2FURL%2F'
```

| Result | Meaning |
|--------|---------|
| `200` with `"threat":"MALWARE"` | Safe Browsing works. Check the `route-verifier` and `api` logs. |
| `404` | The threat lists are missing: `GSB_API_KEY` is invalid, or the first download hasn't finished. Check the `safe-browsing` logs. |
| `000` or no answer | The service isn't running yet. The first download takes several minutes. |

While this doesn't return `200`, Route Verifier checks no routes and logs `Safe Browsing isn't ready` every 5 minutes. It catches up by itself once the lists are there.
