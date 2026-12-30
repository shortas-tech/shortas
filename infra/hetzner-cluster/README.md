# Hetzner cluster

The production environment on Hetzner, a small Kubernetes cluster (k3s) on one server and later three. The plan is in `openspec/changes/hetzner-cluster`. **It is being built:** so far only the databases are here.

| File | Purpose |
|---|---|
| `operators.sh` | Installs the operators for PostgreSQL and MongoDB, with pinned versions |
| `databases/` | Helm chart with all databases, queues and streams |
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

After ClickHouse has started, create its tables once on each copy, with `CLICKHOUSE_REPLICATED=1` and the host `clickhouse-0.clickhouse-copies`, or `clickhouse-1.clickhouse-copies` for the second: `redirect/click-aggregator-api/scripts/apply_migrations.sh`.

| Service | Address |
|---|---|
| PostgreSQL | `postgres-rw:5432`, databases `shortas` and `keycloak` |
| MongoDB | `mongodb://shortas:...@mongodb-rs0/?replicaSet=rs0` |
| RabbitMQ | `rabbitmq:5672`, user `shortas` |
| NATS | `nats:4222` |
| ClickHouse | `clickhouse:8123`, a proxy that chooses the copy |
| Redis, Elasticsearch | `redis:6379`, `elasticsearch:9200` |

## From one server to three

After the two new servers have joined, one step at a time. Wait until each is complete.

1. Cluster DNS on every server: `kubectl -n kube-system scale deployment coredns --replicas=3`
2. Two copies of the operators: `./operators.sh 2`
3. `postgres.copies: 3`. When all three are ready, `postgres.confirmOnSecondCopy: true`. **Not both at once:** writes would stop until the first new copy is complete.
4. `mongodb.copies: 3`
5. For each of `rabbitmq`, `nats` and `keeper`: `./move-member.sh <name> 2`, then `1`. Then set its `spread: true`, which restarts its members one by one.
6. `clickhouse.copies: 2` and `clickhouseProxy.copies: 2`, then create the tables on the second copy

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
