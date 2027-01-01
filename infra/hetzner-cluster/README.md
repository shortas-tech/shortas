# Hetzner cluster

The production environment on Hetzner, a small Kubernetes cluster (k3s) on one server and later three. The plan is in `openspec/changes/hetzner-cluster`. **It is being built:** the two charts, encrypted secrets and releases are here, and can be tried on a development computer. The servers, backups and monitoring are still missing.

| File | Purpose |
|---|---|
| `operators.sh` | Installs the operators for PostgreSQL and MongoDB and cert-manager, with pinned versions, and sets up Traefik |
| `databases/` | Helm chart with all databases, queues and streams |
| `services/` | Helm chart with everything else. A release changes only this |
| `environments/` | One folder for each environment: its values, its encrypted secrets, and GitHub's public keys |
| `secrets.sh` | Creates, edits and applies the secrets |
| `release/` | Releases a commit, on a server or from GitHub |
| `tests/` | What GitHub checks, without access to any environment |
| `keycloak/`, `setup/` | Images for sign-in, and for what a release prepares |
| `development/` | Creates all of it on a development computer |
| `move-member.sh` | Moves one member of RabbitMQ, NATS or ClickHouse's Keeper to another server |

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

**The key** decrypts everything. `create` writes it to `~/.config/shortas/<environment>.key`. Keep copies in two places that don't depend on the cluster, for example a password manager and an offline disk, **together with the cluster's token** from `/var/lib/rancher/k3s/server/token` on the first server. Without the key all secrets are lost, and without the token no snapshot of the cluster can be restored. On the servers the key is `/etc/shortas/age.key`, readable only by root. It is never on GitHub.

`apply` names the services that still use a previous value, with the command to restart them. It refuses to replace the secret for domains and MongoDB's encryption key. A release never touches secrets, because going back to an old commit would then bring back old passwords. It stops before any change if one is missing.

GitHub refuses a pull request with a value that isn't encrypted. The repository is public, so **a secret that was pushed once has to be replaced**, even if it was removed again.

## Releases

In GitHub under *Actions*, choose *Release to Hetzner*, then *Run workflow*. It shows the changes, waits for your approval, and releases exactly those. An empty commit means the newest on `main`. An earlier one goes back to it; changes of the databases stay.

A release prepares the databases, then replaces the services one copy at a time. If a migration fails, no service changes. If a service isn't healthy within 10 minutes, all of them go back. Until then the previous copies keep working.

It runs on the server and goes on if GitHub loses its connection. Its output is kept in the cluster and shown by every server. GitHub shows the output to everyone, so it names no servers and no secrets; the logs of failed containers are only in `/var/log/shortas-release` on the server.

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
2. On every server, as root: `release/install.sh <environment>`. It creates the user `shortas-release`, which has no password and no access to the secrets' key. In the cluster it can only change what the chart of the services contains. Run it again after a change in `release/`.
3. In GitHub, create two environments:

| Environment | Protection | Secrets |
|---|---|---|
| `hetzner-plan` | Only the branch `main` | `HETZNER_SERVERS`, `HETZNER_PLAN_KEY` |
| `hetzner` | Only the branch `main`, **required reviewers** | `HETZNER_SERVERS`, `HETZNER_RELEASE_KEY` |

`HETZNER_SERVERS` has a line for each server: its address and host key, as `ssh-keyscan -t ed25519 <address>` prints them. Compare the key with `/etc/ssh/ssh_host_ed25519_key.pub` on the server. The other two are the private files. Delete them from your computer afterwards.

4. Make the images public, in the settings of each package on GitHub. The servers download them without signing in. Packages are private by default, even in a public repository.

A server only accepts the exact command of each key: one shows changes, the other releases what was approved. **Whoever can change `main` and approve a release controls the services**, and through their containers can read their secrets. So protect both.

## On a development computer

```bash
development/create.sh <commit>
curl -k --connect-to ::127.0.0.1:19443 https://app.shortas.test
```

It takes about 5 minutes and 6 GB of memory. The images `keycloak` and `cluster-setup` of a commit that isn't on `main` have to be built first, from the root of the repository: `docker build -f infra/hetzner-cluster/keycloak/Dockerfile -t ghcr.io/shortas-tech/shortas/keycloak:<commit> .`, and the same for `setup`.

Emails go to a stand-in: `kubectl --context k3d-shortas -n shortas port-forward svc/mail 8025`. Safe Browsing and Cert Bot don't run.

## From one server to three

After the two new servers have joined, one step at a time. Wait until each is complete.

1. Cluster DNS on every server: `kubectl -n kube-system scale deployment coredns --replicas=3`
2. Two copies of the operators: `./operators.sh 2`
3. `postgres.copies: 3`. When all three are ready, `postgres.confirmOnSecondCopy: true`. **Not both at once:** writes would stop until the first new copy is complete.
4. `mongodb.copies: 3`
5. For each of `rabbitmq`, `nats` and `keeper`: `./move-member.sh <name> 2`, then `1`. Then set its `spread: true`, which restarts its members one by one.
6. `clickhouse.copies: 2` and `clickhouseProxy.copies: 2`
7. The services with `three-servers.yaml`. This also creates the tables on the second copy of ClickHouse

At the end the values are those of `three-servers.yaml`.

## When a server is lost

Measured on a development computer with three small servers, while writing constantly. No confirmed change was lost.

| Database | Writes again after |
|---|---|
| PostgreSQL | 80 s |
| MongoDB | 21 s |
| RabbitMQ, NATS | at most 10 s |
| ClickHouse | 22 s |

The volumes of databases are kept when a claim is deleted (`Retain`). Delete them by hand once they aren't needed.

Services were tested with three small servers under constant requests. Emptying a server for maintenance failed no request and lost no click. When one was switched off, single requests failed for about 45 seconds, and the clicks that its copies of Click Router still held were lost: 5 of 11,180.
