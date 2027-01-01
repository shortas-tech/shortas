# Design

## Context

See `proposal.md` for the reasons. What shapes the design:

- One person runs this, so few moving parts matter more than the best possible uptime.
- Decided with the maintainer on 2026-12-29: Hetzner is the entry level; a few hours offline are acceptable if the whole location fails; start with one dedicated server and grow to three; no dependence on one model. **Everything else here is proposed.**
- The first plan used cheap cloud servers (CX53 and CX33, about €123 a month). They can't be ordered, and reports say the whole CX and CAX lines have been unavailable for months.
- Already done in the code: services stop cleanly and report readiness, several copies share their work, readers take over from each other, and visitors' addresses come from the PROXY protocol.
- Nothing deploys automatically. A person starts every release and every change of the infrastructure.
- There are no customers and no data to move.

The numbers below are for the smallest server that will do: 8 cores of its own, 64 GB of memory and two NVMe disks of 512 GB. ECC memory is preferred.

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

### 1. Three equal dedicated servers

| Layout | Per month | Why not |
|---|---|---|
| **3 AX42 and 2 LB11** | about €312 | First choice |
| **3 EX63 and 2 LB11** | about €462 | If the AX42 can't be ordered: same memory, more cores, twice the disk |
| 3 AX102 and 2 LB11 | about €792 | Price |
| 3 from the server auction | varies | Three alike in one location are hard to find. An option for replacing one |
| 3 CPX42, 2 CPX32 and 2 LB11 | about €254 | 16 GB per data server is tight, and CPX can sell out too |
| 3 CCX33, 2 CPX32 and 2 LB11 | about €430 | Price |
| 3 netcup VPS 4000 | about €115 to €130 | No load balancer or hourly billing found, so the entry would be our own work |

Dedicated servers are ordered and managed in Hetzner's Robot, load balancers and buckets in the Console. Before ordering the first, check that two more of its kind can be had later.

Services and databases share the servers. Databases get reserved memory and processor time and a higher priority; services get limits. Any two servers must have room for everything, so no more than about 60% of the memory is reserved in total in stage 2.

**Every service reaches only what it needs.** Each has a rule that names who may connect. k3s applies these rules a moment after a container starts, so its very first connections are refused. All services try again by themselves.

First values, to be corrected by the measurements of stage 1:

| Memory per copy | GB | | GB |
|---|---|---|---|
| ClickHouse | 10 | Click Tracker | 1.5, up to 3 while catching up |
| PostgreSQL, MongoDB | 4 each | Click Router, Click Aggregator | 1 each |
| Redis (1.5 for sessions at 2,000 clicks per second) | 2 | Management API, Keycloak | 1 and 1.5 |
| Elasticsearch | 2 | Other services | 0.25 each, Safe Browsing 3, up to 8 while updating |
| RabbitMQ, NATS | 1 each, Keeper 0.5 | Monitoring and the cluster itself | 5 |

That is about 50 of 64 GB in stage 1, and about 90 of 192 GB in stage 2.

Streams may take 15 GB each, which is more than 5 hours at 2,000 clicks per second. With three members on the one disk of stage 1, all of them together take at most 135 of about 475 GB.

### 2. k3s, prepared for three servers

Moving services after a failure and replacing copies one at a time is what Kubernetes does. k3s is a small distribution of it. Docker Compose would be simpler for one server, but growing would then mean migrating.

The first server is set up as a cluster of one:

- **etcd** as k3s's database, not its single-server default.
- **WireGuard** for traffic between services on different servers, over their normal connection. Hetzner's link between dedicated servers and cloud networks (vSwitch) isn't used: it had an open fault on 2026-12-29.
- A firewall that allows only the load balancers, the other servers, and administration by key. Kubernetes redirects packets before the usual filter sees them, so the rules must come before that, and only a scan from outside proves them. The cluster's API is reached through SSH.
- **Snapshots of etcd** go to the backups twice a day. They can only be restored with the cluster's token, which is kept like the key of the secrets (decision 7).
- **A lost server gets no more connections after 30 to 40 seconds,** instead of Kubernetes' 50 to 70, and its containers start elsewhere a minute later instead of five. In a test the defaults took 68 seconds, and redirects have to be back within 60.

Terraform creates the load balancers, buckets and DNS records. A person orders the dedicated servers, and a script that can be repeated prepares them and joins them to the cluster. The `kube-hetzner` Terraform module from the first plan is made for cloud servers and isn't used.

**Always one or three servers, never two.** With two, losing either one stops the cluster's control and the replicated databases.

### 3. Where data lives

Dedicated servers can't use Hetzner's volumes, so data is on their own disks, mirrored within each server. A store with one copy therefore starts empty when its server is lost.

| Store | Stage 1 | Stage 2 | When its server is lost in stage 2 |
|---|---|---|---|
| PostgreSQL (API and Keycloak), CloudNativePG | 1 copy | 3 | Another copy takes over |
| MongoDB 8, Percona's operator | Replica set of 1 | 3 | Another copy takes over |
| RabbitMQ 4 | 3 on one server | 1 on each | The other two continue |
| NATS, see `replicated-click-stream` | 3 on one server | 1 on each | The other two continue |
| ClickHouse | 1 copy, replicated tables | 2 | The other copy continues |
| ClickHouse's Keepers | 3 on one server | 1 on each | The other two continue |
| Redis | 1 copy | 1 | Starts empty elsewhere: running visits count as new sessions. Clicks are stored without one meanwhile |
| Elasticsearch | 1 copy | 1 | Starts empty elsewhere and is filled by the API. No link search meanwhile |

- **RabbitMQ, NATS and the Keepers run three members from the start**, though that protects nothing in stage 1. Their clusters then only have to be spread out, one member at a time, instead of being created from a single server later. It costs some memory and writes everything three times to the same disk.
- **PostgreSQL confirms a change once a second copy has it,** and MongoDB once a majority has. Losing a server loses nothing that was confirmed. For PostgreSQL this is turned on in a separate step, after all copies are complete: together with adding copies, it stopped writes until the first copy was there (40 seconds in a test, longer with more data).
- **PostgreSQL sorts and searches with ICU.** The operator's default sorts by bytes, and finds nothing in other alphabets.
- **MongoDB starts with one copy.** Growing to three with data and writes caused no interruption in a test.
- **Services use the first copy of ClickHouse, through a small proxy,** and the second only while the first is down or more than 5 seconds behind. For a moment after a switch, a read can miss the last insert. Conversion Attributor bears that: an attributed conversion always wins over an unattributed one, and late ones are checked again.
- **Operators need two copies in stage 2.** When the only copy of PostgreSQL's was lost together with the main database, nothing took over. The same goes for the cluster's DNS, of which k3s starts one copy: without it no service finds another.
- **ClickHouse runs without an operator:** two fixed copies and three Keepers don't need one, and the settings exist. The database engine `Replicated` repeats table changes on every copy, and a new copy creates the tables itself.
- **ClickHouse tables are replicated from the start**, because converting them is simplest without data. The migrations are shared with the local stack and AWS and stay as they are. The migration script puts `Replicated` in front of each engine when told to (`CLICKHOUSE_REPLICATED=1`), and runs once for each copy.
- **An insert that is repeated within an hour is stored once,** in the clicks and in every summary, also on the other copy or when the first attempt failed halfway. Without replication it would be stored twice. After a crash the clicks can come in other batches, which are not recognised.
- **ClickHouse confirms an insert once one copy has it.** Waiting for both would stop storing clicks when one is down. Clicks of the last seconds are lost if that copy's disks are destroyed right then.
- **Redis and Elasticsearch have no lasting disk.** Data on a server's disk would tie them to that server, and they couldn't start elsewhere.
- **RabbitMQ's queues** are declared as ordinary durable queues in the code. Making quorum queues the default for the virtual host avoids code changes. The temporary queues of single consumers stay classic ones by themselves, as a test showed.
- **RabbitMQ 4 drops a message after 20 failed deliveries.** In version 4.4, messages that a service returns don't count, but lost connections do. The Management API gets waiting messages in advance, so 21 restarts during a backlog would delete the results of checks, such as unsafe links. A policy turns the limit off. The API discards messages it can't read, and waits a second before it returns one it can't store.
- **RabbitMQ's settings** are those of the local stack, in `infra/custom/rabbitmq`. A file of definitions replaces the default user and virtual host, so it has to contain both. The minor version is pinned.
- **The search index is filled by the API.** Rebuilding it was possible per workspace once, but that was removed. The copy of the API that processes queued changes also looks every minute whether the index is there and complete. If not, it creates it and adds the links straight from PostgreSQL, 1,000 at a time, in turns with the queued changes. So a change made meanwhile is always applied after the older state. Queueing every link would take over 80 minutes for 100,000.
- **Images** are in Hetzner's Object Storage, not in the cluster. Traefik passes `images.<domain>` on to it and puts the bucket's name into the path.
- **Cert Bot's Let's Encrypt account key** is kept as a secret of the cluster, not on a disk.

### 4. Two load balancers

- **LB click** passes TCP through to Click Router, which handles TLS for customers' domains.
- **LB app** passes TCP through to the ingress (Traefik, part of k3s), which handles TLS for our own names. cert-manager gets their certificates.

Both use the PROXY protocol, so the visitor's address is kept, and reach the servers by their public addresses. That needs a location in the zone `eu-central`: Falkenstein, Nuremberg or Helsinki. They exist from stage 1, so adding servers changes no public address. Both are protected from deletion in Terraform and at Hetzner, because customers' domains point at the first.

**Every server passes connections on to any ready copy** (`externalTrafficPolicy: Cluster`). A copy that is stopping then gets no new ones at once, also when it is the only one on its server. Otherwise the load balancer would send visitors there until its next check. Click Router then sees the address of a server instead of the load balancer's, so it believes PROXY headers from the servers only. These are the first two addresses of each server's part of the cluster's network, `10.42.<n>.0/31`. Copies of services have others, and can't pass as a visitor. The firewall makes sure that only the load balancers can reach those ports.

**The load balancers check the server, not a copy:** port 10256 of each, where Kubernetes says whether the server passes connections on. A check through the ports for visitors reaches any copy. In a test with three servers, one was switched off, the checks reached its dead copies, and the load balancer also took out both healthy servers: nothing was reachable for half a minute. With the check on the servers, only single requests failed, for about 45 seconds, until the cluster gave up the lost server. k3s has to open that port (`healthz-bind-address`), and the firewall allows only the load balancers. The checks use TCP, because it isn't documented whether they send a PROXY header.

**The address from which a load balancer connects isn't documented.** It is probably its public one. The first task on the server measures it, because the firewall needs it.

An LB11 takes 10,000 connections at a time; larger ones take 20,000 (LB21) and 40,000 (LB31). An alert at 60% leaves time to change the type.

### 5. Scaling

| What | Copies | On |
|---|---|---|
| Click Router, API | 2 and up | Processor load |
| Internal APIs, sites, verifiers, Notification Worker, Route Icon Worker, Keycloak | 1 in stage 1, 2 in stage 2 | Fixed |
| Stream readers: Click Tracker, Click Aggregator, Conversion Attributor | 1 in stage 1, 2 in stage 2 | One reads, the other takes over within 30 seconds |
| Cert Bot, Billing Sync, Safe Browsing | 1 | Started elsewhere on failure |
| Servers | 1, then 3 | A person |

Dedicated servers take too long to order for a spike. A spike is covered by spare capacity, by services with a lower priority giving way, and by the stream, which holds clicks until the readers catch up. An alert on lasting high load says when to order more. Later servers may run only services.

In stage 2, copies of one service run on different servers, and maintenance may take away only one at a time.

### 6. Releases

`release.sh <commit>` follows the AWS script: check that all images exist, show the changes, ask, run migrations, replace the services, wait until they are healthy. A failed migration stops the release before any service changes. Services that don't become healthy go back to the previous version by themselves.

Migrations are not undone, so each must work with the previous version of the services. This is already true for AWS.

**A person starts it in GitHub** with "Run workflow", as for AWS. The first start shows the changes and their ID. The second, with that ID, is the approval and releases exactly those. If the cluster has changed in between, it stops. GitHub's own approvals aren't used: the repository becomes private for production, and there they need the Enterprise plan. So nobody is forced to ask a second person. No other event starts the workflow.

**GitHub gets as little access as possible,** because everyone who can read the repository can read the logs of its workflows:

- It connects through SSH, which is open for administration anyway. The cluster's API stays closed.
- It has two keys: one can only show the changes, the other can only release. Neither opens a shell. The second is only available to the start that names the ID of shown changes.
- **The servers read from GitHub with two logins that can't write:** a deploy key of each server for the commits, and a token for the images. Both are needed because the repository and the images are private. The token is one of the encrypted secrets.
- The script runs on the server, with the files of the commit. It refuses commits that aren't on `main`, whatever GitHub asks for.
- The key that decrypts the secrets is on the servers, never on GitHub. Whoever controls a server can read the secrets anyway.
- The output never contains secrets or addresses of servers.

**A release goes on if the connection breaks,** and the workflow connects again to follow it. It tries the next server if one is down. The output and result of the last release are kept in the cluster, so any server can show them. That record also allows only one release at a time. The server that works on it updates it every 5 seconds. If that stops for 30 seconds, the server is taken as lost, and the next release first goes back to the last version that worked.

**A user of its own releases,** not root. It can't read the key of the secrets, and in the cluster it may only change what the chart of the services contains. This isn't a wall: whoever can start any container in the namespace can also read its secrets. The wall is that a server only takes commits from `main`.

**Releases don't touch secrets,** because going back would bring back old passwords. A person applies them on a server. A release stops before any change if a secret is missing.

**If GitHub is down,** the maintainer runs the same script on a server. The images must be on the servers already or be available from the registry, which is GitHub's too, so then only going back to the previous version is certain to work.

**Two images are added for the cluster.** `keycloak` contains the realm and our design, which are too big for a chart. It leaves out what must not reach production: the test user, who is an administrator, and all ways to sign in to the client `shortas-api`, whose password is in the repository. `cluster-setup` contains the migrations of ClickHouse, the templates of emails and Keycloak's settings, so they always fit the commit. The first two run before the services change, the last after.

There are two Helm charts, each with a file of values per environment: one with the databases, which a person changes on its own, and one with the services, which is all a release touches. A tool that deploys whatever is on `main` (Argo CD, Flux) is not used, because deploying is always a person's decision.

### 7. Secrets

Encrypted with SOPS in the repository. Only encrypted values are ever committed. The key is kept in two places outside the cluster, together with the cluster's token. Each environment has its own key, so a rehearsal can't read those of the real one. All of them are made up before the first start, also the two that MongoDB's operator would otherwise create: nothing exists only in the cluster. Losing the key would mean new secrets everywhere; the TXT secret for customers' domains can't be replaced without new DNS records.

Terraform's state must be readable when the location is gone. It is kept in Object Storage of the second location, in a private bucket.

### 8. Backups and rebuilding

| Data | Backup | Lost at most, when restoring |
|---|---|---|
| PostgreSQL | Continuous, at least every 5 minutes, with a daily full copy | 5 minutes |
| MongoDB | Every 5 minutes, with a daily full copy | 5 to 10 minutes |
| ClickHouse | Nightly, as today | A day of statistics |
| Images and logos | Copied nightly | A day |
| NATS, RabbitMQ, Redis | None | What was waiting in them |
| Elasticsearch | None, the API fills it | Nothing |
| etcd | Twice a day | Nothing: the charts create everything again |

Backups go to a bucket in a second Hetzner location. It is in a Hetzner project of its own, so that no key of the environment's project can reach it, and it keeps deleted files for 4 days. **Nothing can be deleted for good in its first 7 days,** not even with the key that the servers hold: the bucket is locked (object lock in compliance mode).

**No longer than 14 days in all,** because the privacy policy and the data processing agreement promise that deleted data is gone from backups by then. To restore any moment of the last 7 days, a full copy is needed for up to 8. Two clean-ups, one of the databases' and one of the bucket, may each take a day, and the bucket keeps deleted files for 4: 14 together. ClickHouse keeps one weekly chain instead of the two that its script keeps by default (`BACKUP_KEEP_CHAINS=1`). A program in the cluster looks at the age of every file and raises an alert at 14 days. In stage 1 they are the only protection against losing the server, so they are tested before anything else runs there.

A rebuild needs new servers. Dedicated ones can take long to arrive, so the runbook also covers cloud servers of any type that can be ordered.

- **Only servers lost, location still there:** the load balancers and their addresses stay.
- **Location lost:** the load balancers get new addresses. Domains that use the CNAME from `custom-domain-cname` follow by themselves; those with an A record need their owners to change it.

### 9. Monitoring

Prometheus, Alertmanager, Grafana and Loki run in the cluster and are reached through SSH. A service outside Hetzner opens a short link and the API every minute, because monitoring inside can't report that the cluster is gone. Prometheus also sends it a regular sign of life. The cluster's own database offers its metrics only without encryption, so its speed is measured at the cluster's API instead.

Alerts at the start: a dropped click, clicks deleted from a stream before they were read, clicks without a session because Redis is away, a reader falling behind, a database with a missing copy, an overdue backup, a certificate that can't be renewed, a failing disk, memory or disk above 75%, load balancer connections above 60%, and lasting high processor load.

### 10. From one server to three

1. Order two more servers of the same kind in the same location, well before the first paying customer.
2. Prepare them with the script and join them to the cluster. Check that the three agree before going on.
3. Add them to both load balancers.
4. Run the cluster's DNS on every server and two copies of each operator. Raise the copies of services, then of PostgreSQL, MongoDB and ClickHouse, one store at a time, waiting until each new copy is complete.
5. Move members of RabbitMQ, NATS and the Keepers to the new servers, one at a time, with `move-member.sh`. Each starts empty and catches up from the other two.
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
- [Redis starting elsewhere takes a minute or more] → Clicks are stored without a session meanwhile, and counted.
- [An upgrade of k3s or an operator breaks something] → Versions are pinned. In stage 1, upgrades mean a short interruption.

## Migration Plan

1. Prepare everything that needs no server, and try it in a cluster on a development computer. Order the first server, on which `replicated-click-stream` runs its trial.
2. Set up stage 1 and release to it, without public DNS. Pass the stage 1 tests.
3. Go through "Before going live" in the deployment docs, and point DNS at the load balancers. Free users may come.
4. Extend to stage 2 and pass its tests. Paying customers may come.
5. Remove the old files in `infra/hetzner`.

Until step 3, going back means deleting the cluster. After it, going back means releasing the previous commit.

## Open Questions

None of these blocks the work that needs no server.

- **Location:** whichever of Falkenstein, Nuremberg and Helsinki delivers a suitable server first, and another of them for the backups.
- **The name customers point their domains at.** Proposed: `links.shortas.com`. It must be fixed before the first customer adds a domain.
- **The service that checks from outside,** and where alerts go. Proposed: email, and one that can also send a message to a phone.
- **Expected peak in the first year.** It sets the rate for the tests, not the layout. Until then: 10,000 clicks per second.
