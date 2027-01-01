# Hetzner cluster

The production environment on Hetzner, a small Kubernetes cluster (k3s) on one server and later three. The plan is in `openspec/changes/hetzner-cluster`. **Nothing runs in production yet:** all parts are here and were tried on a development computer, but not on servers of Hetzner. What to do about alerts, and how to repair, restore and rebuild, is in the [runbook](../../docs/operate/hetzner-runbook.md).

| File | Purpose |
|---|---|
| `terraform/`, `terraform.sh` | Load balancers, buckets and DNS |
| `rehearsal/` | Rehearses everything on servers rented by the hour |
| `server/setup.sh` | Prepares a server and joins it to the cluster |
| `operators.sh` | Installs the operators for PostgreSQL and MongoDB and cert-manager, with pinned versions, and sets up Traefik |
| `databases/` | Helm chart with all databases, queues and streams |
| `services/` | Helm chart with everything else. A release changes only this |
| `monitoring/` | Helm chart with Prometheus, Alertmanager, Grafana and Loki |
| `restore.sh` | Restores backups |
| `environments/` | One folder for each environment: its values, its encrypted secrets, and GitHub's public keys |
| `secrets.sh` | Creates, edits and applies the secrets |
| `release/` | Releases a commit, on a server or from GitHub |
| `tests/` | What GitHub checks, without access to any environment |
| `keycloak/`, `setup/` | Images for sign-in, and for what a release prepares and for backups |
| `development/` | Creates all of it on a development computer |
| `move-member.sh` | Moves one member of RabbitMQ, NATS or ClickHouse's Keeper to another server |

## A new environment

In this order. Each step is explained below.

1. In Hetzner's Console, create two projects: one for the environment, and one for its backups. Order the server in Robot, in the same location as the load balancers. Install Debian 13 with the two disks mirrored (`SWRAIDLEVEL 1`) and your SSH key.
2. Create the [secrets](#secrets) and the values in `environments/<environment>/`. `environments/development` has an example of each file.
3. Apply the [Terraform](#load-balancers-buckets-and-dns).
4. Set up the [server](#a-server).
5. On the server: `./operators.sh`, `./secrets.sh apply <environment>`, then the [databases](#databases) and the [monitoring](#monitoring).
6. [Release](#releases) a commit.
7. Check that [every backup has arrived](#backups), and [restore each](../../docs/operate/hetzner-runbook.md#restoring) before anything else runs there.

Before the first one, [rehearse it](rehearsal/README.md) on servers rented by the hour. That is an environment of its own, with its own two projects, key and domain, and can't reach the real one's.

## Load balancers, buckets and DNS

Terraform creates them, always started by a person: GitHub only validates it. Servers aren't part of it, because dedicated ones are ordered by hand.

| File in `environments/<environment>/` | Contains |
|---|---|
| `backups.tfvars` | `name`, `location` of the servers, and `backup_location`, which must be another one |
| `platform.tfvars` | `name`, `location`, `domain`, `short_link_names`, and `dns_zone` if Hetzner serves the DNS |
| `servers.tfvars.json` | `{"servers": {"one": "<public IPv4>"}}`. Git ignores it, because addresses of servers don't belong in the repository |

Create a key for Object Storage in each of the two projects, and an API token in the first. Create the bucket for Terraform's own state once, in the project of the backups:

```bash
export BACKUPS_ACCESS_KEY=... BACKUPS_SECRET_KEY=... STORAGE_ACCESS_KEY=... STORAGE_SECRET_KEY=... HCLOUD_TOKEN=...
aws() { AWS_ACCESS_KEY_ID=$BACKUPS_ACCESS_KEY AWS_SECRET_ACCESS_KEY=$BACKUPS_SECRET_KEY AWS_DEFAULT_REGION=nbg1 command aws --endpoint-url https://nbg1.your-objectstorage.com "$@"; }
aws s3 mb s3://<name>-state
aws s3api put-bucket-versioning --bucket <name>-state --versioning-configuration Status=Enabled

./terraform.sh <environment> backups apply
./terraform.sh <environment> platform apply
```

Only one person may apply at a time: Hetzner's storage can't lock the state. The outputs show the addresses of the load balancers, which the servers and `services.yaml` need, and the DNS records.

Terraform refuses to delete or replace a load balancer or a bucket, because customers' domains point at the first. For an environment that will be deleted, set `protected = false` in both files **before creating it**.

## A server

`server/setup.sh` needs Debian 13 or Ubuntu 24.04. Send it the files of `main` from your computer, in the root of the repository. The server needs no access to GitHub for that:

```bash
git fetch && git archive origin/main infra/hetzner-cluster redirect \
  | ssh root@<address> 'rm -rf /opt/shortas && mkdir -p /opt/shortas && tar -x -C /opt/shortas'
```

Then on the server, with two files that only root can read:

```bash
cd /opt/shortas/infra/hetzner-cluster
install -d /etc/shortas
# /etc/shortas/age.key       the key of the secrets
# /etc/shortas/servers.json  {"servers": {"one": "<IPv4>"}, "loadBalancers": ["<IPv4>", "<IPv4>"], "mirrored": true}
server/setup.sh <environment> one           # the first server
server/setup.sh <environment> two one       # a later one, which joins the first
```

It installs updates, checks that the disks are mirrored, closes everything but SSH to the internet, encrypts the network between servers, and starts k3s, whose own database is saved to the backups twice a day. **Run it again whenever `servers.json` or this folder changes, on every server,** after sending the files again. If nothing is different it changes nothing.

- **The firewall** lets in SSH with a key, the other servers, and the load balancers on their ports. The cluster's API is only reachable from the servers: use `kubectl` there.
- **`loadBalancers`** are the addresses from which they connect. Hetzner doesn't document them; they are probably the public ones.
- **Updates** come every night. Restarting a server for a new kernel is [up to you](../../docs/operate/hetzner-runbook.md#restarting-a-server).

## Databases

`databases/values.yaml` is for one server, and `three-servers.yaml` adds what differs with three. What belongs to one environment is in `environments/<environment>/databases.yaml`.

```bash
./operators.sh
helm upgrade --install databases databases --namespace shortas --values environments/<environment>/databases.yaml
```

These secrets have to exist in the namespace `shortas` first. [`secrets.sh`](#secrets) makes them up. Passwords of your own may only contain letters and digits.

| Secret | Keys |
|---|---|
| `postgres-shortas`, `postgres-keycloak` (type `kubernetes.io/basic-auth`) | `username` (`shortas`, `keycloak`), `password` |
| `mongodb-shortas` | `password` |
| `rabbitmq` | `password`, `erlang-cookie` |
| `clickhouse` | `password`, and with Object Storage `cold-storage-access-key`, `cold-storage-secret-key` |
| `redis` | `password` |
| `backups` | `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`: the key of the backups' project |

`secrets.sh` also makes up `mongodb-system-users` and `mongodb-mongodb-encryption-key`. MongoDB's operator would create them itself otherwise, and then they would exist only in the cluster. **MongoDB's files can't be read without that encryption key.**

The tables of ClickHouse are created by the chart of the services.

| Service | Address |
|---|---|
| PostgreSQL | `postgres-rw:5432`, databases `shortas` and `keycloak` |
| MongoDB | `mongodb://shortas:...@mongodb-rs0/?replicaSet=rs0` |
| RabbitMQ | `rabbitmq:5672`, user `shortas` |
| NATS | `nats:4222` |
| ClickHouse | `clickhouse:8123`, a proxy that chooses the copy |
| Redis, Elasticsearch | `redis:6379`, `elasticsearch:9200` |

### Backups

Set `backups` in `databases.yaml`: the bucket in the other location, the bucket with the images, and as `image` the `cluster-setup` of any released commit. It only has to change when `setup/backups/` does. What is saved when, and how to restore it, is in the [runbook](../../docs/operate/hetzner-runbook.md#backups).

```bash
kubectl -n shortas exec deploy/backups-watch -- cat /tmp/www/metrics   # when each newest and oldest file was written
```

## Services

`services/values.yaml` is for one server and explains each setting. `three-servers.yaml` and `environments/<environment>/services.yaml` work as for the databases. `domain`, `image.tag`, `shortLinks.ipv4`, `objectStorage.bucket`, `email` and `certificates.email` have to be set.

A [release](#releases) installs this chart. Before the services change, two jobs create the tables of ClickHouse and copy the templates of emails. If one fails, nothing else changes. A third sets up Keycloak afterwards. Their logs stay until the next release: `kubectl -n shortas logs job/setup-clickhouse`, `-templates`, `-keycloak`.

These secrets are needed besides those of the databases:

| Secret | Keys |
|---|---|
| `keycloak-admin` | `username`, `password`, `administrators`: emails that get the admin panel, separated by commas. It may be empty. They must have signed up; the next release then gives them access |
| `email` | `username`, `password` of the mail server |
| `object-storage` | `access-key`, `secret-key` |
| `domains` | `txt-secret`. **Never change it**, see [the deployment docs](../../docs/operate/deployment.md#the-secret-for-domains-txt-records) |
| `safe-browsing` | `api-key` |
| `polar`, only with paid plans | `access-token`, `webhook-secret` |

**Entry.** The load balancer of short links sends ports 80 and 443 to 30080 and 30443 of every server, the one of our own names to 31080 and 31443. Both put a PROXY header in front. They must check port 10256, never the ports for visitors.

**Stopping.** A copy still accepts requests for `acceptSeconds` after it was asked to stop, and Kubernetes waits 20 seconds longer than that. Its other work ends within 9.

**Cert Bot's account at Let's Encrypt** is created at its first start and lost when it starts elsewhere. Keep it as a secret, then set `certificates.accountSecret: cert-bot-account`:

```bash
kubectl -n shortas exec deploy/cert-bot -- cat /etc/cert-bot/account.key
infra/hetzner-cluster/secrets.sh edit <environment>   # add "cert-bot-account": {"account.key": "..."}, with \" for each "
```

Do this again after changing `certificates.shortLinksDirectory`, because an account belongs to one directory.

## Secrets

They are in `environments/<environment>/secrets.json`, encrypted with [SOPS](https://github.com/getsops/sops). The names can be read there, the values can't. You need `sops`, `age` and `jq`.

```bash
./secrets.sh create <environment>   # makes up all passwords, and the key
./secrets.sh edit <environment>     # fill in what comes from others, such as the mail server's password
./secrets.sh apply <environment>    # on a server, as root: stores them in the cluster
```

**The key** decrypts everything. `create` writes it to `~/.config/shortas/<environment>.key`. Keep copies in two places that don't depend on the cluster, for example a password manager and an offline disk. Without it all secrets are lost, and with them the cluster's token, which is one of them and is needed to restore a snapshot of the cluster. On the servers the key is `/etc/shortas/age.key`, readable only by root. It is never on GitHub.

`apply` names the services that still use a previous value, with the command to restart them. It refuses to replace the secret for domains and MongoDB's encryption key. A release never touches secrets, because going back to an old commit would then bring back old passwords. It stops before any change if one is missing.

**The login for the images** is `registry` under `server`, because servers need it before there is a cluster. Our images are private and have to stay so: GitHub can't make a public package private again. Create a [classic token](https://github.com/settings/tokens) with only the permission `read:packages`, the only kind that GitHub's registry accepts here. It can read every package its account can, so use an account of its own that may only read this repository. After a change, commit it, and run `server/setup.sh` on one server after the other.

**Without a valid token, servers can't download any image from `ghcr.io`,** also not public ones of others. Running copies go on, but nothing starts on a server that doesn't have the image yet. So give the token no end date, or replace it well before.

GitHub refuses a pull request with a value that isn't encrypted. **A secret that was pushed once has to be replaced**, even if it was removed again.

## Releases

In GitHub under *Actions*, choose *Release to Hetzner*, then *Run workflow*. A release takes two starts:

1. **Show the changes:** leave *ID of the changes* empty. An empty commit means the newest on `main`. An earlier one goes back to it; changes of the databases stay. Nothing is changed yet. The summary of the run shows the commit and an ID.
2. **Release them:** run the workflow again with that commit and ID. The server releases exactly what was shown. If anything has changed in between, it refuses, and you start again.

A release prepares the databases, then replaces the services one copy at a time. If a migration fails, no service changes. If a service isn't healthy within 10 minutes, all of them go back. Until then the previous copies keep working.

It runs on the server and goes on if GitHub loses its connection. Its output is kept in the cluster and shown by every server. Everyone who can read the repository can read the output, so it names no servers and no secrets; the logs of failed containers are only in `/var/log/shortas-release` on the server.

**Without GitHub,** on any server as root:

```bash
shortas-release <commit>          # shows the changes and asks
shortas-release <commit> --plan   # only shows them
shortas-release --status          # the last release, or the running one
```

If the registry doesn't answer either, only commits that ran before can be released.

**If a server is lost during its release,** start one again. It notices within 30 seconds, and first goes back to the last version that worked.

### Setting it up

1. Make two keys: `ssh-keygen -t ed25519 -N '' -C '' -f github-plan`, and the same with `github-release`. Commit the two `.pub` files to `environments/<environment>/`.
2. On every server, as root: `release/install.sh <environment>`. It creates the user `shortas-release`, which has no password and no access to the secrets' key. In the cluster it can only change what the chart of the services contains. Run it again after a change in `release/`. `server/setup.sh` does all of this, too.
   It also makes a key with which this server reads the repository, and shows it until GitHub accepts it. Allow it in the repository under *Settings*, *Deploy keys*, **without write access**. An organization may have to allow deploy keys first.
3. In GitHub, create two environments. Under *Deployment branches and tags* choose *Selected branches and tags* and add `main`, or the workflow refuses to run. In a private repository, environments need GitHub's Team plan:

| Environment | Protection | Secrets |
|---|---|---|
| `hetzner-plan` | Only the branch `main` | `HETZNER_SERVERS`, `HETZNER_PLAN_KEY` |
| `hetzner` | Only the branch `main` | `HETZNER_SERVERS`, `HETZNER_RELEASE_KEY` |

`HETZNER_SERVERS` has a line for each server: its address and host key, as `ssh-keyscan -t ed25519 <address>` prints them. Compare the key with `/etc/ssh/ssh_host_ed25519_key.pub` on the server. The other two are the private files. Delete them from your computer afterwards.

A server only accepts the exact command of each key: one shows changes, the other releases changes whose ID it is given. **Whoever can change `main` and start workflows controls the services**, and through their containers can read their secrets. GitHub doesn't ask a second person, because private repositories only have that with its Enterprise plan. So give write access to few people, and protect `main`.

## Monitoring

```bash
helm upgrade --install monitoring monitoring --namespace monitoring --values environments/<environment>/monitoring.yaml
```

With three servers, add `--values monitoring/three-servers.yaml` before the others. `email` in the values says where alerts go. They are sent with the services' mail password, and logs are stored with the services' key for Object Storage: `secrets.sh` copies both. Two secrets are added by hand, under `monitoring`:

| Key | Purpose |
|---|---|
| `hcloud-token` | Reads how full the load balancers are. Create it in the Console with the permission to read only |
| `sign-of-life-url` | Address of a check at a service outside Hetzner, which raises an alarm when it isn't called every minute |

**The service outside** must also open a short link and `https://api.<domain>/health/live` every minute. Nothing inside can report that the whole cluster is gone.

How to open Grafana is in the [runbook](../../docs/operate/hetzner-runbook.md#first-look). Alerts are in `monitoring/files/`. Each needs an entry in the runbook and a test in `tests/alerts_test.yml`, which GitHub checks.

## On a development computer

```bash
development/create.sh <commit>
curl -k --connect-to ::127.0.0.1:19443 https://app.shortas.test
```

It takes about 5 minutes and 6 GB of memory. The images `keycloak` and `cluster-setup` of a commit that isn't on `main` have to be built first, from the root of the repository: `docker build -f infra/hetzner-cluster/keycloak/Dockerfile -t ghcr.io/shortas-tech/shortas/keycloak:<commit> .`, and the same for `setup`.

Emails go to a stand-in: `kubectl --context k3d-shortas -n shortas port-forward svc/mail 8025`. Safe Browsing and Cert Bot don't run. `development/create.sh <commit> monitoring` also installs the monitoring, which needs 1 GB more.

## From one server to three

After the two new servers have joined, one step at a time. Wait until each is complete.

1. Cluster DNS on every server: `server/setup.sh` has done this
2. Two copies of the operators: `./operators.sh 2`
3. `postgres.copies: 3`. When all three are ready, `postgres.confirmOnSecondCopy: true`. **Not both at once:** writes would stop until the first new copy is complete.
4. `mongodb.copies: 3`
5. For each of `rabbitmq`, `nats` and `keeper`: `./move-member.sh <name> 2`, then `1`. Then set its `spread: true`, which restarts its members one by one.
6. `clickhouse.copies: 2` and `clickhouseProxy.copies: 2`
7. The services with `three-servers.yaml`. This also creates the tables on the second copy of ClickHouse
8. The monitoring with `monitoring/three-servers.yaml`

At the end the values are those of `three-servers.yaml`.

## When a server is lost

Measured on a development computer with three small servers, while writing constantly. No confirmed change was lost.

| Database | Writes again after |
|---|---|
| PostgreSQL | 65 s, also when its operator and its backups were on the same server |
| MongoDB | 21 s |
| RabbitMQ, NATS | at most 10 s |
| ClickHouse | 22 s |

The volumes of databases are kept when a claim is deleted (`Retain`). Delete them by hand once they aren't needed.

A server that is switched off gets no more connections after 40 seconds, and its containers start elsewhere a minute later.

Services were tested with three small servers under constant requests. Emptying a server for maintenance failed no request and lost no click. When one was switched off, single requests failed for about 45 seconds, and the clicks that its copies of Click Router still held were lost: 5 of 11,180.
