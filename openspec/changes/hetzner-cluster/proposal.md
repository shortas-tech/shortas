# Proposal

## Why

AWS is too expensive for the start, so Hetzner becomes the first production environment. The current four-server setup in `infra/hetzner` keeps all databases on one server, is set up by hand, and from its configuration probably doesn't work as written. Launch needs an affordable setup that handles spikes and that grows, before the first paying customer, into one that survives losing a server.

## What Changes

- **BREAKING** (Hetzner only): `infra/hetzner` is replaced by a small Kubernetes cluster (k3s) on dedicated servers in one Hetzner location, behind two load balancers.
- **It starts with one server and grows to three** without being rebuilt:

  | Stage | Servers | When a server fails |
  |---|---|---|
  | 1, before customers | 1 AX42 | Offline until the server is replaced and restored from backup |
  | 2, before the first paying customer | 3 AX42 | Services and databases continue on the other two, without a person acting |

- **Services scale by themselves** within the servers' capacity. Spikes are met with spare capacity; servers are added by a person.
- **Releases** are one command, started by hand, that brings one commit to the cluster: migrations first, then services one copy at a time, going back if they aren't healthy. Images are the ones already published. Nothing deploys on merge.
- **Backups** go to a second location. Losing the whole location means rebuilding from them. A few hours offline are accepted for that, and the rebuild is rehearsed.
- **Monitoring** with alerts, and one check from outside the cluster.
- **Load and failure tests** must pass on three servers before the first paying customer.

`infra/hetzner-budget` stays for demos. Further AWS work pauses; what exists there stays.

Not included: adding servers automatically, surviving the loss of a location without downtime, several readers per stream, and the AWS target of 40,000 clicks per second.

## Cost

Per month before VAT, Object Storage and traffic, from Hetzner's prices on 2026-12-29:

| Stage | Servers | 2 LB11 | Total | Setup, once |
|---|---|---|---|---|
| 1 | €99 | €14.98 | about €114 | €49 |
| 2 | €297 | €14.98 | about €312 | another €98 |

## Capabilities

### New Capabilities

- `hetzner-operations`: how the Hetzner environment is created, extended, released, watched, backed up and restored, and which failures it survives at each stage.

### Modified Capabilities

None.

## Impact

- **Depends on** `safe-service-scaling` and `replicated-click-stream`. `custom-domain-cname` must be done before the first customer.
- **`infra/hetzner`**: replaced.
- **`redirect/click-aggregator-api/migrations`**: ClickHouse tables must be able to be replicated, without changing the local stack or AWS.
- **`.github`**: a release workflow that is only started by hand, and checks of the new files.
- **Docs**: deployment, admin panel, and a runbook for Hetzner.
- **RabbitMQ** moves from version 3 to 4.
