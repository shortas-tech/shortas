# Design

## Context

See `proposal.md` for the reasons. What shapes the design:

- One person runs this, so few moving parts matter more than the best possible uptime.
- Decided with the maintainer on 2026-12-29: Hetzner is the entry level; a few hours offline are acceptable if the whole location fails; start with one AX42 and grow to three. **Everything else here is proposed.**
- The first plan used cheap cloud servers (CX53 and CX33, about €123 a month). They can't be ordered, and reports say the whole CX and CAX lines have been unavailable for months.
- Nothing deploys automatically. A person starts every release and every change of the infrastructure.
- There are no customers and no data to move.

An AX42 has 8 cores of its own, 64 GB of memory and two 512 GB disks.

The current `infra/hetzner` can't be the base. Read from its files, not tried:

- Keycloak and Loki listen only on `127.0.0.1` of the platform node, but the app nodes call them over the network.
- App nodes can't resolve `spu`, the address Fluvio gives its clients.
- Click Router gets the load balancer's address instead of the visitor's.

```
 short links -> LB click          dashboard, API, sites -> LB app
                   |                                          |
        +----------+-----------+----------------------+-------+
        |                      |                      |
 +------+--------+      +------+--------+      +------+--------+
 | server 1      |      | server 2      |      | server 3      |
 | stage 1 and 2 | <--> | stage 2       | <--> | stage 2       |
 | k3s control   |      | k3s control   |      | k3s control   |
 | services      |      | services      |      | services      |
 | databases     |      | databases     |      | databases     |
 +------+--------+      +------+--------+      +------+--------+
        |                      |                      |
        +----------------------+----------------------+
                               |
         Object Storage: cold clicks, images; backups elsewhere
```

## Goals / Non-Goals

**Goals:**

- Stage 2 survives the loss of any one server without a person acting.
- Going from stage 1 to 2 changes no public address and rebuilds nothing.
- Redirects come first: when something is short, statistics fall behind before redirects slow down.
- Create the whole environment from the repository, also as a temporary copy for rehearsals.

**Non-Goals:**

- Surviving a lost server in stage 1, or a lost location without downtime.
- Adding servers or scaling databases automatically.

## Decisions

### 1. Three AX42

| Layout | Per month | Why not |
|---|---|---|
| **3 AX42 and 2 LB11** | about €312 | Chosen |
| 3 CPX42, 2 CPX32 and 2 LB11 | about €254 | 16 GB per data server is tight, and CPX can sell out too |
| 3 CCX33, 2 CPX32 and 2 LB11 | about €430 | Price |
| 3 netcup VPS 4000 | about €115 to €130 | No load balancer or hourly billing found, so the entry would be our own work |

Services and databases share the servers. Databases get reserved memory and processor time and a higher priority; services get limits. Any two servers must have room for everything, so no more than about 60% of the memory is reserved in total.

### 2. k3s, prepared for three servers

Moving services after a failure and replacing copies one at a time is what Kubernetes does. k3s is a small distribution of it. Docker Compose would be simpler for one server, but growing would then mean migrating.

The first server is set up as a cluster of one:

- **etcd** as k3s's database, not its single-server default.
- **WireGuard** for traffic between services on different servers, over their normal connection. Hetzner's link between dedicated servers and cloud networks (vSwitch) isn't used: it had an open fault on 2026-12-29.
- A firewall that allows only the load balancers, the other servers, and administration.

Terraform creates the load balancers, buckets and DNS records. A person orders the dedicated servers, and a script that can be repeated prepares them and joins them to the cluster. The `kube-hetzner` Terraform module from the first plan is made for cloud servers and isn't used.

**Always one or three servers, never two.** With two, losing either one stops the cluster's control and the replicated databases.

### 3. Where data lives

Dedicated servers can't use Hetzner's volumes, so data is on their own disks, mirrored within each server. A store with one copy therefore starts empty when its server is lost.

| Store | Stage 1 | Stage 2 | When its server is lost in stage 2 |
|---|---|---|---|
| PostgreSQL (API and Keycloak), CloudNativePG operator | 1 copy | 3 | Another copy takes over |
| MongoDB, with an operator that supports continuous backup | Replica set of 1 | 3 | Another copy takes over |
| RabbitMQ 4 | 3 on one server | 1 on each | The other two continue |
| NATS, see `replicated-click-stream` | 3 on one server | 1 on each | The other two continue |
| ClickHouse | 1 copy, replicated tables | 2, and 3 Keepers | The other copy continues |
| Redis | 1 copy | 1 | Starts empty elsewhere: running visits count as new sessions |
| Elasticsearch | 1 copy | 1 | Starts empty elsewhere and is rebuilt. No link search meanwhile |

- **RabbitMQ and NATS run three members from the start**, though that protects nothing in stage 1. Their clusters then only have to be spread out, one member at a time, instead of being created from a single server later. It costs some memory and writes everything three times to the same disk.
- **ClickHouse tables are replicated from the start**, because converting them is simplest without data. The migrations are shared with the local stack and AWS, which must keep working unchanged.
- **RabbitMQ's queues** are declared as ordinary durable queues in the code. Making quorum queues the default for the virtual host avoids code changes. Temporary queues of single consumers stay as they are.
- **Cert Bot's Let's Encrypt account key** is kept as a secret of the cluster, not on a disk.

### 4. Two load balancers

- **LB click** passes TCP through to Click Router, which handles TLS for customers' domains.
- **LB app** passes TCP through to the ingress, which handles TLS for our own names.

Both use the PROXY protocol, so the visitor's address is kept, and reach the servers by their public addresses. They exist from stage 1, so adding servers changes no public address. Both are protected from deletion in Terraform and at Hetzner, because customers' domains point at the first.

An LB11 takes 10,000 connections at a time; larger ones take 20,000 (LB21) and 40,000 (LB31). An alert at 60% leaves time to change the type.

### 5. Scaling

| What | Copies | On |
|---|---|---|
| Click Router, API | 2 and up | Processor load |
| Internal APIs, sites, Route Icon Worker | 1 in stage 1, 2 in stage 2 | Fixed |
| Stream readers, Cert Bot | 1 active | Restarted elsewhere on failure |
| Servers | 1, then 3 | A person |

Dedicated servers take too long to order for a spike. A spike is covered by spare capacity, by services with a lower priority giving way, and by the stream, which holds clicks until the readers catch up. An alert on lasting high load says when to order more. Later servers may run only services.

In stage 2, copies of one service run on different servers, and maintenance may take away only one at a time.

### 6. Releases

`release.sh <commit>` follows the AWS script: check that all images exist, show the changes, ask, run migrations, replace the services, wait until they are healthy. A failed migration stops the release before any service changes. Services that don't become healthy go back to the previous version by themselves.

Migrations are not undone, so each must work with the previous version of the services. This is already true for AWS.

There is one Helm chart, with a file of values per environment. A tool that deploys whatever is on `main` (Argo CD, Flux) is not used, because deploying is always a person's decision.

### 7. Secrets

Encrypted with SOPS in the repository, which is public, so only encrypted values are ever committed. The key is kept in two places outside the cluster. Losing it would mean new secrets everywhere; the TXT secret for customers' domains can't be replaced without new DNS records.

Terraform's state must be readable when the location is gone. It is kept in Object Storage of the second location, in a private bucket.

### 8. Backups and rebuilding

| Data | Backup | Lost at most, when restoring |
|---|---|---|
| PostgreSQL | Continuous, with a daily full copy | A few minutes |
| MongoDB | Continuous, with a daily full copy | A few minutes |
| ClickHouse | Nightly, as today | A day of statistics |
| Images and logos | Copied nightly | A day |
| NATS, RabbitMQ, Redis | None | What was waiting in them |
| Elasticsearch | None, if the index can be rebuilt | Nothing |

Backups go to a bucket in a second Hetzner location, with credentials that only the backups have. In stage 1 they are the only protection against losing the server, so they are tested before anything else runs there.

A rebuild needs new servers. Dedicated ones can take long to arrive, so the runbook also covers cloud servers of any type that can be ordered.

- **Only servers lost, location still there:** the load balancers and their addresses stay.
- **Location lost:** the load balancers get new addresses. Domains that use the CNAME from `custom-domain-cname` follow by themselves; those with an A record need their owners to change it.

### 9. Monitoring

Prometheus, Grafana and Loki run in the cluster. A check outside Hetzner opens a short link and the API every minute, because monitoring inside can't report that the cluster is gone.

Alerts at the start: a dropped click, a reader falling behind, a database with a missing copy, an overdue backup, a certificate that can't be renewed, a failing disk, memory or disk above 75%, load balancer connections above 60%, and lasting high processor load.

### 10. From one server to three

1. Order two AX42 in the same location, well before the first paying customer.
2. Prepare them with the script and join them to the cluster. Check that the three agree before going on.
3. Add them to both load balancers.
4. Raise the copies of services, then of PostgreSQL, MongoDB and ClickHouse, one store at a time, waiting until each new copy is complete.
5. Move members of RabbitMQ and NATS to the new servers, one at a time. Each starts empty and catches up from the other two.
6. Run the stage 2 tests below.

Short links stay online throughout. Each step can be stopped or undone before the next.

This is rehearsed on three small cloud servers paid by the hour, if any type can be ordered: start with one, add two under load, and check that no click is lost. Otherwise the first real extension is the rehearsal, which is why it happens before there are customers.

### 11. Tests

**Stage 1**, before anything is public:

1. Restore every backup into an empty cluster, and write down how long it takes.
2. Measure one copy of Click Router, and set limits and copies from that.
3. A sudden spike to 10,000 clicks per second: redirects stay fast, no click is lost. The rate is a proposal, as in `replicated-click-stream`.
4. A release under load, one with a broken migration, and one that doesn't become healthy.

**Stage 2**, before the first paying customer:

5. The spike again, on three servers.
6. Turn off each server in turn under load.
7. Stop both copies of ClickHouse for an hour under load.
8. Rebuild in a second location from backups alone, on whatever servers can be ordered there.

## Risks / Trade-offs

- [Stage 1 has no protection against a failed server, and a new one may take long to arrive] → Accepted while there are no paying customers. Backups in a second location, and a rebuild on cloud servers.
- [The other two servers arrive late: Hetzner reported longer delivery times on 2026-12-21] → Order early. No paying customer before stage 2 has passed its tests.
- [Services and databases compete for the same servers] → Reservations, limits and priorities. A fourth server for services only is the way out.
- [etcd shares disks with databases and is sensitive to slow ones] → Watch its write times, and put it on a disk of its own if they rise.
- [Three members of NATS and RabbitMQ on one server suggest a safety that isn't there] → The runbook and the dashboard say that stage 1 has none.
- [Growing from one to three has not been tried] → The rehearsal in decision 10.
- [Kubernetes is much to learn for one person] → Few add-ons, a runbook for every alert, and the rehearsals above.
- [Everything is in one Hetzner account] → Decide before launch whether one backup copy also goes to another provider.
- [An upgrade of k3s or an operator breaks something] → Versions are pinned. In stage 1, upgrades mean a short interruption.

## Migration Plan

1. Finish `safe-service-scaling`. Order the first AX42, on which `replicated-click-stream` runs its trial.
2. Set up stage 1 and release to it, without public DNS. Pass the stage 1 tests.
3. Finish `custom-domain-cname`, go through "Before going live" in the deployment docs, and point DNS at the load balancers. Free users may come.
4. Extend to stage 2 and pass its tests. Paying customers may come.
5. Remove the old files in `infra/hetzner`.

Until step 3, going back means deleting the cluster. After it, going back means releasing the previous commit.

## Open Questions

- Which location, and which second one for backups? This depends on delivery times.
- What is the expected peak in the first year? It sets the rate for the tests, not the layout.
- Can the search index be rebuilt completely from PostgreSQL? The API has a reindex per workspace. If that isn't enough, it needs a backup.
- From which address do the load balancers reach the servers? The firewall and the trusted proxies need it.
