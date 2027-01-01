# Hetzner runbook

What to do when an alert arrives, and how to change, repair and rebuild the cluster on Hetzner. Every alert links to its entry here. How the cluster is built is in [`infra/hetzner-cluster`](../../infra/hetzner-cluster/README.md).

**With one server nothing is protected against losing it.** RabbitMQ, NATS and ClickHouse's Keepers have three members then, but on the same disk. Only the backups help.

## First look

Sign in to a server with `ssh root@<address>`. `kubectl` and `helm` work there, in the folder `infra/hetzner-cluster` under `/opt/shortas`.

```bash
kubectl get nodes
kubectl get pods --all-namespaces | grep -vE 'Running|Completed'   # what doesn't run
kubectl -n shortas describe pod <pod>                              # why: see the end
kubectl -n shortas logs deploy/<service> --since 30m
```

Graphs, alerts and logs, from your own computer:

```bash
ssh -L 3000:localhost:3000 root@<address> kubectl -n monitoring port-forward svc/grafana 3000
```

Then open `http://localhost:3000`. Logs are under Explore, source Loki, such as `{app="api"} |= "ERROR"`. They are kept for 14 days. For Alertmanager, such as to silence an alert, do the same with `9093` and `pod/alertmanager-0`.

**Most important first:** redirects, then accepting clicks, then the dashboard and API, then statistics. Statistics may fall behind: clicks wait in NATS.

**If it began with a release,** release the previous commit: see [Releases](../../infra/hetzner-cluster/README.md#releases).

## Alerts

You get an email when an alert starts and one when it is over. Critical ones are repeated every hour, the others once a day.

### ClicksDropped

Click Router keeps 100,000 clicks per copy while NATS refuses them, then drops new ones. Dropped clicks are lost; visitors were still redirected.

1. `kubectl -n shortas get pods -l app=nats`. Two of the three members must be ready. If not, see [DatabaseCopyMissing](#databasecopymissing).
2. If NATS is fine, look at the logs of `click-router` for why it can't reach it, and at the server's processor and disk in Grafana.

### ClicksDeletedUnread

A stream was full, so it deleted its oldest clicks before a reader got to them. They are lost. Find out why the reader was so late: see [ReaderBehind](#readerbehind).

### ReaderBehind

Clicks wait for more than 5 minutes. The alert names the reader: `click-tracker`, `click-aggregator` or `conversion-attributor`. Nothing is lost while the stream has room, which is for more than 5 hours at 2,000 clicks per second.

1. Is the reader running, and what do its logs say? `Reading the stream failed` names the cause.
2. `click-aggregator` and `conversion-attributor` need ClickHouse, and wait for it. Is it up? See [DatabaseCopyMissing](#databasecopymissing).
3. If it is running and only slow, look at its processor time and memory in Grafana and raise `cpu` and `memoryLimit` in `services.yaml`. More copies don't help: one reads, the others wait to take over.

### SessionsUnavailable

Click Tracker doesn't reach Redis, so it stores clicks without a session. Running visits count as new ones afterwards. Redis starts again by itself, empty, also on another server. If it doesn't: `kubectl -n shortas describe pod -l app=redis`.

### ServiceDown

No copy of a service has been running for 3 minutes. `kubectl -n shortas describe pod -l app=<service>` shows why at the end:

| It says | Then |
|---|---|
| `OOMKilled` | Raise its `memory` in `services.yaml` |
| `ImagePullBackOff` | The registry is down, or [the login for it](https://github.com/shortas-tech/shortas/blob/main/infra/hetzner-cluster/README.md#secrets) isn't valid any more. Running copies aren't affected |
| `Insufficient memory` or `cpu` | The servers are full: see [MemoryFull](#memoryfull) |
| `CrashLoopBackOff` | Its logs: `kubectl -n shortas logs deploy/<service> --previous` |

### CopiesMissing

A service works, but for 15 minutes not with all its copies, so the next failure would take it down. Look for the reason as in [ServiceDown](#servicedown).

### RedirectErrors

More than 5% of short links fail. Look at the logs of `click-router`. Most often MongoDB doesn't answer. If it began with a release, go back.

### MetricsMissing

Something doesn't answer Prometheus, so alerts about it can't work. If it also isn't running, its own alert says so. If it is running, look at its logs, and whether a rule forbids the connection: `kubectl -n shortas get networkpolicies`.

### DatabaseCopyMissing

A copy of a database or a member of a queue isn't ready, or is more than 5 minutes behind. With three servers everything works on without it, but the next failure may stop it.

1. Is a server gone? Then this stays open until it is back or [replaced](#replacing-a-server). Nothing else is needed.
2. Otherwise `kubectl -n shortas describe pod <pod>` and its logs.
3. A copy that is up but can't catch up can be made new, as long as the **others are complete**:

| | |
|---|---|
| RabbitMQ, NATS, Keeper | `./move-member.sh <name> <number>` |
| PostgreSQL | `kubectl -n shortas delete pvc/<pod> pod/<pod>`. Never the main one: `kubectl -n shortas get cluster postgres` names it |
| MongoDB | `kubectl -n shortas delete pvc/mongod-data-<pod> pod/<pod>` |
| ClickHouse | `kubectl -n shortas delete pvc/data-<pod> pod/<pod>`, then release again: that creates its tables |

Redis and Elasticsearch have one copy and start empty elsewhere. The API fills the search by itself.

### BackupOverdue

There is no new backup, or saving PostgreSQL's changes fails. With one server this is as urgent as it gets: **backups are all there is.**

| The alert names | Look at |
|---|---|
| `postgres`, `postgres-changes` | `kubectl -n shortas get backups`, and `kubectl -n shortas logs <main pod> -c plugin-barman-cloud` |
| `mongodb`, `mongodb-changes` | `kubectl -n shortas get psmdb-backup`, and `kubectl -n shortas logs mongodb-rs0-0 -c backup-agent` |
| `clickhouse`, `images` | `kubectl -n shortas logs job/<newest job of backup-...>` |
| `cluster` | `journalctl -u k3s \| grep -i snapshot` on each server |

If all fail, the key in the secret `backups` or the bucket is the reason. Start one at once after repairing it: `kubectl -n shortas create job --from=cronjob/backup-clickhouse now`, the same with `backup-images`, or `k3s etcd-snapshot save`.

### BackupsUnchecked

The program that looks into the bucket of the backups gets no answer. `kubectl -n shortas logs deploy/backups-watch` says why.

### BackupTooOld

A backup contains files that are older than the [14 days we promise](#backups). Usually there was a rebuild, and the copies from before it are still there: step 8 of [Rebuilding](#rebuilding) deletes them. The bucket removes them for good 4 days later.

### CertificateNotRenewed

One of our own names gets no new certificate. `kubectl -n shortas describe certificate <name>` and `kubectl -n shortas get challenges` say why. Let's Encrypt must reach the name on port 80, so its DNS record has to lead to the load balancer `names`.

### CustomerCertificateNotRenewed

Domains of customers end within 14 days. Their names are in the logs: `{app="cert-bot"} |= "Certificate expires soon"`. Usually a customer's domain no longer points at us, and nothing has to be done. If it is many at once, look at the other logs of `cert-bot`.

### ServerDown

With three servers, everything goes on without one: redirects within a minute, the rest within ten. Clicks that its copies of Click Router still held are lost.

1. Is it only the network? Look at [Hetzner's status page](https://status.hetzner.com/), and at the server in Robot.
2. Restart it in Robot. It joins again by itself, and its databases catch up. [DatabaseCopyMissing](#databasecopymissing) stays open until they have.
3. If it doesn't come back, [replace it](#replacing-a-server). Don't wait: losing a second one stops everything.

With one server, everything is down until it is back. If it doesn't come back, [rebuild](#rebuilding).

### DiskFull

More than 75% is used. `du -xh / --max-depth 6 | sort -h | tail -30` on the server.

- **Old volumes:** they stay when a claim is deleted. `kubectl get persistentvolumes` lists those that are `Released`. Look whether they are needed, then delete each and its folder below `/var/lib/rancher/k3s/storage`.
- **ClickHouse:** is cold storage on? Then clicks older than 30 days are in Object Storage.
- **Otherwise** it is real growth: order servers with larger disks.

### DiskFailing

A mirror lacks a disk, or a disk reports errors. Everything works on, but the next failure loses the server.

1. `cat /proc/mdstat` and `smartctl -a /dev/nvme0` (and `nvme1`) show which one it is. Note its serial number.
2. With three servers, [empty the server](#restarting-a-server) first.
3. Take the disk out of each mirror, such as `mdadm /dev/md2 --fail /dev/nvme0n1p3 --remove /dev/nvme0n1p3`.
4. Ask for the replacement in Robot, with the serial number.
5. Copy the partitions from the healthy disk and add the new one to each mirror. [Hetzner describes it](https://docs.hetzner.com/robot/dedicated-server/raid/exchanging-hard-disks-in-a-software-raid/). Don't forget the boot loader.

### MemoryFull

More than 75% has been used for 15 minutes. Grafana shows which container takes it. Databases are the last to be stopped when memory runs out, services the first. Lower the copies of what isn't urgent, or order another server.

### ProcessorBusy

A server has been busy for half an hour. Redirects go first, so statistics fall behind before visitors notice. If it is more than a peak, order servers: delivery can take long.

### ClusterDatabaseSlow

The cluster's own database (etcd) waits for the disk. If that gets worse, servers lose contact with each other. Look for what writes much, in Grafana and with `iostat -x 5`. A lasting problem needs a disk of its own for `/var/lib/rancher/k3s/server/db`.

### LoadBalancerFull

More than 60% of the possible connections are open. Set `load_balancer_type` to the next larger one and [apply the Terraform](../../infra/hetzner-cluster/README.md#load-balancers-buckets-and-dns). The addresses stay.

### LoadBalancerMissesServer

A load balancer doesn't reach a server on port 10256. If the server is up, its firewall doesn't know the address of the load balancer: compare `/etc/shortas/servers.json`.

### SignOfLife

This alert is always on and goes to the service outside, never to you. If that service says it is missing, the monitoring or the whole cluster is down. Check a short link first. If it works: `kubectl -n monitoring get pods`.

## Growing from one server to three

Order both together, of the same kind and in the same location. **Never run two servers for longer than it takes to add the third:** losing either one would stop the cluster.

1. Add both to `/etc/shortas/servers.json` on the first server, and run its setup again. It opens the firewall for them.
2. [Set up](../../infra/hetzner-cluster/README.md#a-server) each new one with the first as the server to join, one after the other. Then run the setup on all three once more, for the copies of the cluster's DNS.
3. Add them to `servers.tfvars.json` and apply the Terraform, so that the load balancers use them.
4. Spread the databases and services: [From one server to three](../../infra/hetzner-cluster/README.md#from-one-server-to-three).
5. Add the new servers to `HETZNER_SERVERS` on GitHub.

Short links stay online, and no address changes.

## Replacing a server

With three servers. Order a new one of the same kind, or take one from the server auction.

1. Remove the old one from the cluster, if it is gone for good: `kubectl delete node <name>`. This also takes it out of the cluster's database.
2. Release its volumes. For each claim that was on it, delete the claim and the pod, as in [DatabaseCopyMissing](#databasecopymissing). Otherwise they wait for the old server for ever.
3. Put the new one into `servers.json` instead of the old one, on all servers, and run the setup on the two that are left.
4. Set up the new one and join it. New copies start on it by themselves.
5. Change `servers.tfvars.json`, apply the Terraform, and change `HETZNER_SERVERS` on GitHub.

## Restarting a server

Updates are installed every night, but a new kernel needs a restart. With three servers, one at a time, when no alert is open:

```bash
kubectl drain <name> --ignore-daemonsets --delete-emptydir-data
reboot                                   # on that server
kubectl uncordon <name>                  # once it is back
```

`drain` waits while it would take away a second copy of something. With one server, just restart it: everything is offline for a few minutes, and clicks in that time are lost with the redirects.

## Upgrading

Read the notes of each version first, and make a backup. In this order, one thing at a time:

- **k3s:** change the version and sums at the top of `server/setup.sh`, then run it on one server after the other. Never skip a minor version.
- **Operators:** the versions in `operators.sh`, then run it. PostgreSQL's operator and its backups have to fit each other.
- **Databases:** the images in `databases/values.yaml`, then `helm upgrade`. Small versions only. A new major version of PostgreSQL, MongoDB or RabbitMQ needs a plan of its own.

With one server, each means a short interruption.

## Backups

| What | How often | Kept in the bucket of the backups under |
|---|---|---|
| PostgreSQL | changes at least every 5 minutes, everything at 01:00 UTC | `postgres/` |
| MongoDB | changes every 5 minutes, everything at 01:30 | `mongodb/` |
| ClickHouse | 02:00, everything on Sundays, otherwise what is new | `clickhouse/` |
| Images of links | 03:00 | `images/` |
| The cluster's own objects | 00:00 and 12:00 | `etcd/` |

**Nothing may be older than 14 days,** because the privacy policy promises that deleted data is gone by then. A full copy is used for up to 8 days, so that any moment of the last 7 can be restored. After that it is deleted, and the bucket keeps it for 4 more days. The two clean-ups may each take a day.

**Nobody can delete a backup in its first 7 days,** not even with the key that the servers have. The bucket is locked.

**What has no backup,** and is lost with its last copy:

| | What is lost |
|---|---|
| NATS | Clicks that weren't stored yet. Normally a few seconds |
| RabbitMQ | Waiting work: emails, checks of links and domains, changes on the way to Click Router. See step 7 of [Rebuilding](#rebuilding) |
| Redis | Running visits count as new ones |
| Elasticsearch | Nothing: the API fills it again |
| Grafana, Prometheus | Graphs of the past |

## Restoring

`restore.sh`, on a server. Moments are in UTC. A change can be restored 5 minutes after it was made.

**Something was deleted by mistake.** Restore next to what is running, and copy back what is missing:

```bash
./restore.sh postgres beside "2027-01-31 12:00:00"
kubectl -n shortas exec -it postgres-restored-1 -c postgres -- psql shortas
./restore.sh mongodb beside "2027-01-31 12:00:00"     # if Click Router's data is affected
./restore.sh clickhouse beside                        # database shortas_restored
./restore.sh images replace "2027-01-31 12:00:00"     # brings back what is missing or different
./restore.sh remove                                   # deletes the copies again
```

A link is in both PostgreSQL and MongoDB. Put back into PostgreSQL what was lost, then save the link once in the dashboard: that sends it to Click Router.

**The cluster's own objects** (etcd) are normally created again from the repository. To go back to a snapshot instead, on the first server:

```bash
systemctl stop k3s
k3s server --cluster-reset --cluster-reset-restore-path=<name of the file in etcd/>
systemctl start k3s
```

Other servers then have to join again with an empty `/var/lib/rancher/k3s/server/db`.

## Rebuilding

When all servers are gone. You need the repository, the key of the secrets, and Hetzner's two projects. Everything else comes from the backups. If dedicated servers take too long, take any cloud server with 8 processors and 32 GB, and set `mirrored` to `false`. `./terraform.sh <environment> servers apply` orders them, with the values in `servers.tfvars`: see `terraform/servers/main.tf`.

1. If the location still exists, the load balancers and their addresses stay. If not, change `location` and remove the old load balancers from Terraform's state with `terraform state rm`, then apply it. New addresses follow: change DNS, and tell customers whose domains use an A record.
2. [Set up one server.](../../infra/hetzner-cluster/README.md#a-server) Install the operators and apply the secrets.
3. In `databases.yaml`, give PostgreSQL's backups a new folder, and name the old one:

   ```yaml
   postgres:
     archive: postgres-2
     restore: { from: postgres }
   ```

   Install the databases. PostgreSQL restores itself while it starts.
4. `./restore.sh mongodb replace`, `./restore.sh clickhouse replace`, and `./restore.sh images replace` if the images are gone, too.
5. Release the last commit, and install the monitoring.
6. Check a link, signing in, statistics, and the certificate of a customer's domain. Then put the server into `servers.tfvars.json` and apply the Terraform.
7. Links that were changed in the last minutes may differ between PostgreSQL and MongoDB. Compare the newest changes in the dashboard with what the links do, and save those again that differ.
8. After 8 days, delete the copies from before the rebuild: nothing cleans them up by itself. [BackupTooOld](#backuptooold) reminds you if you forget.

   ```bash
   # MongoDB: everything from before the day of the rebuild
   kubectl -n shortas exec mongodb-rs0-0 -c backup-agent -- pbm cleanup --older-than 2027-01-31 --yes --wait
   # PostgreSQL: the old folder, with the key of the backups
   aws --endpoint-url https://<location>.your-objectstorage.com s3 rm --recursive s3://<bucket>/postgres/<old folder>/
   ```
9. Write down below how long it took.

| Date | What | Time |
|---|---|---|
| 2027-01-01 | Development computer, hardly any data. Not rehearsed yet on real servers | 3 minutes |

Rehearse it at least every six months.
