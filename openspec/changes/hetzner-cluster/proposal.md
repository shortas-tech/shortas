# Proposal

## Why

AWS is too expensive for the start, so Hetzner becomes the first production environment. The current four-server setup in `infra/hetzner` keeps all databases on one server, is set up by hand, can't grow or shrink, and from its configuration probably doesn't work as written. Launch needs an affordable setup that survives losing a server and handles spikes.

## What Changes

- **BREAKING** (Hetzner only): `infra/hetzner` is replaced by a small Kubernetes cluster (k3s) in one Hetzner location, created with Terraform: three servers for databases and cluster control, two or more for the services, and two load balancers.
- **Services scale by themselves.** Click Router and the Management API run at least two copies and get more under load. App servers are added and removed between two and six.
- **Losing any one server** is handled without a person: services keep running elsewhere, and replicated databases switch over.
- **Releases** are one command, started by hand, that brings one commit to the cluster: migrations first, then services one copy at a time, going back if they aren't healthy. Images are the ones already published. Nothing deploys on merge.
- **Backups** go to a second location. Losing the whole location means rebuilding from them within a few hours, which is accepted for launch and rehearsed before it.
- **Monitoring** with alerts, and one check from outside the cluster.
- **Load and failure tests** must pass before launch.

`infra/hetzner-budget` stays for demos. Further AWS work pauses; what exists there stays.

Not included: surviving the loss of a location without downtime, a ClickHouse cluster, several readers per stream, and the AWS target of 40,000 clicks per second.

## Cost

About €123 a month before VAT, volumes, Object Storage and extra servers, from Hetzner's prices on 2026-12-29: 3 CX53 (€89.97), 2 CX33 (€17.98), 2 LB11 (€14.98).

## Capabilities

### New Capabilities

- `hetzner-operations`: how the Hetzner environment is created, released, scaled, watched, backed up and restored, and which failures it survives.

### Modified Capabilities

None.

## Impact

- **Depends on** `safe-service-scaling` and `replicated-click-stream`. `custom-domain-cname` must be done before the first customer.
- **`infra/hetzner`**: replaced.
- **`.github`**: a release workflow that is only started by hand, and checks of the new files.
- **Docs**: deployment, admin panel, and a runbook for Hetzner.
- **RabbitMQ** moves from version 3 to 4.
