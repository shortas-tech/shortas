# Proposal

## Why

AWS is too expensive for the start, so Hetzner becomes the first production environment. The current four-server setup in `infra/hetzner` keeps all databases on one server, is set up by hand, and from its configuration probably doesn't work as written. Launch needs an affordable setup that handles spikes and that grows, before the first paying customer, into one that survives losing a server.

## What Changes

- **BREAKING** (Hetzner only): `infra/hetzner` is replaced by a small Kubernetes cluster (k3s) on dedicated servers in one Hetzner location, behind two load balancers.
- **It starts with one server and grows to three** without being rebuilt:

  | Stage | Servers | When a server fails |
  |---|---|---|
  | 1, before customers | 1 | Offline until the server is replaced and restored from backup |
  | 2, before the first paying customer | 3 | Services and databases continue on the other two, without a person acting |

- **Any dedicated server will do** that has at least 8 cores, 64 GB of memory and two NVMe disks of 512 GB. The plan doesn't depend on one model, because availability changes.
- **Services scale by themselves** within the servers' capacity. Spikes are met with spare capacity; servers are added by a person.
- **Releases** are started by hand in GitHub, like those to AWS, show their changes, and need a second start for exactly those. A release brings one commit to the cluster: migrations first, then services one copy at a time, going back if they aren't healthy. Images are the ones already published. Nothing deploys on merge.
- **Backups** go to a second location. Losing the whole location means rebuilding from them. A few hours offline are accepted for that, and the rebuild is rehearsed.
- **The search index fills itself** when it is empty. Rebuilding it isn't possible today, and Elasticsearch gets neither a second copy nor a backup.
- **Monitoring** with alerts, and one check from outside the cluster.
- **Load and failure tests** must pass on three servers before the first paying customer.

`infra/hetzner-budget` stays for demos. Further AWS work pauses; what exists there stays.

Not included: adding servers automatically, surviving the loss of a location without downtime, several readers per stream, and the AWS target of 40,000 clicks per second.

## Cost

Per month before VAT, Object Storage and traffic, with 2 load balancers of the type LB11 (€14.98), from Hetzner's prices on 2026-12-29:

| Server | Stage 1 | Stage 2 | Setup, once per server |
|---|---|---|---|
| AX42: 8 cores, 64 GB, 2 × 512 GB | about €114 | about €312 | €49 |
| EX63, if the AX42 can't be ordered: 20 cores, 64 GB, 2 × 1 TB | about €164 | about €462 | €74 |

## Capabilities

### New Capabilities

- `hetzner-operations`: how the Hetzner environment is created, extended, released, watched, backed up and restored, and which failures it survives at each stage.

### Modified Capabilities

None.

## Impact

- **Depends on** `replicated-click-stream`, whose trial on the first server decides about NATS. `safe-service-scaling` and `custom-domain-cname` are done.
- **`infra/hetzner`**: replaced.
- **`redirect/click-aggregator-api/migrations`**: ClickHouse tables must be able to be replicated, without changing the local stack or AWS. The migration script does that, the migrations stay.
- **`api`**: filling the search index.
- **`.github`**: a release workflow that only a person can start, and checks of the new files.
- **Docs**: deployment, admin panel, and a runbook for Hetzner.
- **RabbitMQ** moves from version 3 to 4.
