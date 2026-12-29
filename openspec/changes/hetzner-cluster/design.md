# Design

## Context

See `proposal.md` for the reasons. What shapes the design:

- One person runs this, so few moving parts matter more than the best possible uptime.
- Decided with the maintainer on 2026-12-29: Hetzner is the entry level, any single server may fail, a few hours offline are acceptable if the whole location fails, and the €123 layout is the basis. **Everything else here is proposed.**
- Terraform never deploys automatically. A person starts every release.
- There are no customers and no data to move.

The current `infra/hetzner` can't be the base. Read from its files, not tried:

- Keycloak and Loki listen only on `127.0.0.1` of the platform node, but the app nodes call them over the network.
- App nodes can't resolve `spu`, the address Fluvio gives its clients.
- Click Router gets the load balancer's address instead of the visitor's.

```
 short links -> LB click          dashboard, API, sites -> LB app
                   |                                          |
 +-----------------+------------------------------------------+---+
 | app servers: 2 x CX33, up to 6                                 |
 |   Click Router (2+)   API (2+)   ingress   sites   workers     |
 +----------------------------+-----------------------------------+
                              |
 +----------------------------+-----------------------------------+
 | data servers: 3 x CX53, fixed, also run the k3s control plane  |
 |   3 copies: PostgreSQL, MongoDB, RabbitMQ, NATS                |
 |   1 copy:   ClickHouse, Redis, Elasticsearch, monitoring       |
 +----------------------------+-----------------------------------+
                              |
        Object Storage: cold clicks, images; backups elsewhere
```

## Goals / Non-Goals

**Goals:**

- Survive the loss of any one server without a person acting.
- Redirects come first: when something is short, statistics fall behind before redirects slow down.
- Create the whole environment from the repository, also as a temporary copy for rehearsals.

**Non-Goals:**

- Surviving a lost location without downtime.
- Scaling databases automatically.

## Decisions

### 1. k3s, created with Terraform

Growing, shrinking and moving services after a failure is what Kubernetes does. k3s is a small distribution of it, and the `kube-hetzner` Terraform module covers Hetzner's network, load balancers, volumes and autoscaler. Its version is pinned.

- **Improved Docker Compose:** simpler, but nothing restarts services on another server or adds servers.
- **Talos (`hcloud-k8s` module):** servers can't be changed by hand, which is safer, but it is harder to learn and to debug.

### 2. Two groups of servers

Databases and services are kept apart, so a spike doesn't take processor time and memory from the databases. The control plane shares the data servers.

| Layout | Cost | Why not |
|---|---|---|
| Everything on 3 CX53 | about €105 | Services compete with databases in a spike |
| **Data and app servers** | **about €123** | Chosen |
| Also 3 CX33 for control | about €150 | Little gain at this size. Can be added later |

If an app server is lost and no new one can be ordered, Click Router and the API may run on data servers, with strict limits. This is an emergency path, not normal placement.

### 3. Where data lives

| Store | Copies | Disk | When its server is lost |
|---|---|---|---|
| PostgreSQL (API and Keycloak) | 3, CloudNativePG operator | server | Another copy takes over |
| MongoDB | 3, with an operator that supports continuous backup | server | Another copy takes over |
| RabbitMQ 4 | 3 | server | Durable queues must be quorum queues to survive |
| NATS | 3, see `replicated-click-stream` | server | The other two continue |
| ClickHouse | 1 | Hetzner volume | Starts on another data server. No statistics meanwhile, clicks wait in the stream |
| Redis | 1 | Hetzner volume | Starts elsewhere. Click Tracker waits meanwhile |
| Elasticsearch | 1 | Hetzner volume | Starts elsewhere. No link search meanwhile |

Stores with three copies use the servers' own faster disks. Those with one copy use volumes, which can move to another server in the same location. Any two data servers must have room for everything on the third.

RabbitMQ's queues are declared as ordinary durable queues in the code. Making quorum queues the default for the virtual host avoids code changes; temporary queues of single consumers stay as they are.

### 4. Two load balancers

- **LB click** passes TCP through to Click Router, which handles TLS for customers' domains. It uses the PROXY protocol, so the visitor's address is kept.
- **LB app** leads to the ingress, which handles TLS for our own names.

Both are protected from deletion in Terraform and at Hetzner, because customers' domains point at the first. An LB11 takes 10,000 connections at a time; larger ones take 20,000 (LB21) and 40,000 (LB31). An alert at 60% leaves time to change the type.

### 5. Scaling

| What | Range | On |
|---|---|---|
| Click Router, API | 2 and up | Processor load |
| Internal APIs, sites, Route Icon Worker | 2 | Fixed at first |
| Stream readers, Cert Bot | 1 active | Restarted elsewhere on failure |
| App servers | 2 to 6 | Copies that find no room |

New servers take minutes, so they don't help at the start of a spike. That is covered by spare capacity on the running servers, and by the stream, which holds clicks until the readers catch up. Scaling up is quick and scaling down slow. The autoscaler may use several server types, because a type can be sold out.

Copies of one service run on different servers, and maintenance may take away only one at a time.

### 6. Releases

`release.sh <commit>` follows the AWS script: check that all images exist, show the changes, ask, run migrations, replace the services, wait until they are healthy. A failed migration stops the release before any service changes. Services that don't become healthy go back to the previous version by themselves.

Migrations are not undone, so each must work with the previous version of the services. This is already true for AWS.

Each environment has one Helm chart with a file of values. A tool that deploys whatever is on `main` (Argo CD, Flux) is not used, because deploying is always a person's decision.

### 7. Secrets

Encrypted with SOPS in the repository, which is public, so only encrypted values are ever committed. The key is kept in two places outside the cluster. Losing it would mean new secrets everywhere; the TXT secret for customers' domains can't be replaced without new DNS records.

Terraform's state holds secrets too, and must be readable when the location is gone. It is kept in Object Storage of the second location, in a private bucket.

### 8. Backups and rebuilding

| Data | Backup | Lost at most, if the location is lost |
|---|---|---|
| PostgreSQL | Continuous, with a daily full copy | A few minutes |
| MongoDB | Continuous, with a daily full copy | A few minutes |
| ClickHouse | Nightly, as today | A day of statistics |
| Images and logos | Copied nightly | A day |
| NATS, RabbitMQ, Redis | None | What was waiting in them |
| Elasticsearch | None, if the index can be rebuilt | Nothing |

Backups go to a bucket in a second Hetzner location, with credentials that only the backups have.

A rebuild creates the cluster in another location and restores into it. **The load balancers get new addresses.** Domains that use the CNAME from `custom-domain-cname` follow by themselves; those with an A record need their owners to change it.

### 9. Monitoring

Prometheus, Grafana and Loki run in the cluster. A check outside Hetzner opens a short link and the API every minute, because monitoring inside can't report that the cluster is gone.

Alerts at the start: a dropped click, a reader falling behind, a database with a missing copy, an overdue backup, a certificate that can't be renewed, memory or disk above 75%, load balancer connections above 60%, and app servers at their highest number.

### 10. Tests before launch

On a temporary second cluster, deleted afterwards:

1. Measure one copy of Click Router, and set the limits and the number of copies from that.
2. A sudden spike to 10,000 clicks per second: redirects stay fast, no click is lost. The rate is a proposal, as in `replicated-click-stream`.
3. Turn off each server in turn under load.
4. Stop ClickHouse for an hour under load.
5. A release under load, one with a broken migration, and one that doesn't become healthy.
6. Rebuild in a second location from backups alone, and write down how long it took.

## Risks / Trade-offs

- [Servers can't be ordered: on 2026-12-29 Hetzner's pages showed every cloud type as unavailable] → Check in the console before starting. Allow several types, keep spare capacity, and let services run on data servers in an emergency.
- [Shared processors vary in speed] → Measure on real servers. Move the data servers to dedicated ones (CCX) if databases suffer, which costs far more.
- [Two CX33 may be too small for the services] → Not measured. Test 1 decides.
- [Two app servers with one lost leave half the capacity] → The emergency path in decision 2, and automatic replacement.
- [The control plane shares disks with databases, and is sensitive to slow disks] → Watch its write times. Separate control servers are the way out.
- [Kubernetes is much to learn for one person] → Few add-ons, a runbook for every alert, and the rehearsals above.
- [Everything is in one Hetzner account] → Decide before launch whether one backup copy also goes to another provider.
- [An upgrade of k3s or an operator breaks something] → Versions are pinned, and upgrades are tried on a temporary cluster.

## Migration Plan

1. Finish `safe-service-scaling` and `replicated-click-stream`.
2. Create the cluster and release to it, without public DNS.
3. Pass the tests of decision 10.
4. Finish `custom-domain-cname`, go through "Before going live" in the deployment docs, and point DNS at the load balancers.
5. Remove the old files in `infra/hetzner`.

Until step 4, going back means deleting the cluster. After it, going back means releasing the previous commit.

## Open Questions

- Which location, and which second one for backups? This depends on where servers can be ordered.
- What is the expected peak in the first year? It sets the rate for the tests, not the layout.
- Can the search index be rebuilt completely from PostgreSQL? If not, it needs a backup.
