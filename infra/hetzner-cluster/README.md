# Hetzner cluster

The production environment on Hetzner, a small Kubernetes cluster (k3s) on one server and later three. The plan is in `openspec/changes/hetzner-cluster`. **It is being built:** the two charts are here, and can be tried on a development computer. Releases, encrypted secrets, the servers, backups and monitoring are still missing.

| File | Purpose |
|---|---|
| `operators.sh` | Installs the operators for PostgreSQL and MongoDB and cert-manager, with pinned versions, and sets up Traefik |
| `databases/` | Helm chart with all databases, queues and streams |
| `services/` | Helm chart with everything else. A release changes only this |
| `keycloak/`, `setup/` | Images for sign-in, and for what a release prepares |
| `development/` | Creates all of it on a development computer |
| `move-member.sh` | Moves one member of RabbitMQ, NATS or ClickHouse's Keeper to another server |

## Databases

`databases/values.yaml` is for one server, `three-servers.yaml` adds what differs with three, and `development.yaml` needs little memory.

```bash
./operators.sh
helm upgrade --install databases databases --namespace shortas
```

These secrets have to exist in the namespace `shortas` first. Use letters and digits only.

| Secret | Keys |
|---|---|
| `postgres-shortas`, `postgres-keycloak` (type `kubernetes.io/basic-auth`) | `username` (`shortas`, `keycloak`), `password` |
| `mongodb-shortas` | `password` |
| `rabbitmq` | `password`, `erlang-cookie` |
| `clickhouse` | `password`, and with Object Storage `cold-storage-access-key`, `cold-storage-secret-key` |
| `redis` | `password` |

MongoDB's operator creates `mongodb-system-users` and `mongodb-mongodb-encryption-key` itself. **MongoDB's files can't be read without that encryption key.**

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

`services/values.yaml` is for one server and explains each setting. `three-servers.yaml` and `development.yaml` work as for the databases. `domain`, `image.tag`, `shortLinks.ipv4`, `objectStorage.bucket`, `email` and `certificates.email` have to be set.

```bash
helm upgrade --install services services --namespace shortas --values <environment>.yaml \
  --set image.tag=<commit> --wait --timeout 10m
```

Before the services change, two jobs create the tables of ClickHouse and copy the templates of emails. If one fails, nothing else changes. A third sets up Keycloak afterwards. Their logs stay until the next release: `kubectl -n shortas logs job/setup-clickhouse`, `-templates`, `-keycloak`.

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
kubectl -n shortas exec deploy/cert-bot -- cat /etc/cert-bot/account.key |
  kubectl -n shortas create secret generic cert-bot-account --from-file=account.key=/dev/stdin
```

Do this again after changing `certificates.shortLinksDirectory`, because an account belongs to one directory.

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
