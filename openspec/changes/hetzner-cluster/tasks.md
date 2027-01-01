# Tasks

Groups 1 to 5 need no server. Each task is done once its check has passed.

## 1. Changes to the code

- [x] 1.1 Let the Management API fill a missing or empty search index from its database, in one copy only and in turns with the outbox. Test with 100,000 links, links changed meanwhile, and two copies
- [x] 1.2 Let the ClickHouse migration script create replicated tables when told to. Test that both ways give the same tables and figures, that a repeated insert is stored once, that a second copy gets everything, and that the local stack and AWS are unchanged
- [x] 1.3 Run the services against RabbitMQ 4 with quorum queues as the default and no delivery limit. Test temporary queues, delayed retries of notifications, the icon queue, and a check result while PostgreSQL is away for 5 minutes. Then move the local stack to version 4

## 2. Chart of the databases

- [x] 2.1 PostgreSQL with CloudNativePG, for the API and Keycloak, confirming changes on a second copy once there is one
- [x] 2.2 MongoDB with Percona's operator. Check that one copy grows to three with data in it, or start with three
- [x] 2.3 RabbitMQ, NATS and ClickHouse's Keeper with three members, which can be on one server and be moved to others one at a time
- [x] 2.4 ClickHouse with one or two copies, and old clicks in Object Storage. Services use one copy, and the other only when that is down or behind, so that Conversion Attributor reads what it has just stored
- [x] 2.5 Redis and Elasticsearch without lasting disks
- [x] 2.6 Reserved memory and processor time, limits and priorities, as in the design

## 3. Chart of the services

- [x] 3.1 All services with their settings, health checks, limits, priorities and number of copies per stage. `APP__SHUTDOWN__ACCEPT_SECONDS` and the time to stop fit together
- [x] 3.2 Keycloak with its realm, email, and sign-in for AI assistants, as in the budget setup
- [x] 3.3 Entry for short links and for our own names, with the PROXY protocol, certificates for our names, and the visitor's address trusted only from the servers
- [x] 3.4 More copies of Click Router and the Management API on load, copies on different servers, and maintenance taking one at a time
- [x] 3.5 Rules for which service may talk to which, so that only the Management API and the workers reach the internal APIs
- [x] 3.6 Create everything in a cluster on a development computer: a link redirects, its click appears in the statistics, search and sign-in work

## 4. Release, secrets and checks

- [x] 4.1 Secrets encrypted with SOPS, and a check on GitHub that refuses unencrypted ones. The key is on the servers and in two places outside, not on GitHub. Describe where it and the cluster's token are kept
- [x] 4.2 `release.sh <commit>`: check that the commit is on `main` and its images exist, show the changes, ask, migrate, replace, wait, go back. Tests like those of the AWS script
- [x] 4.3 Try it in the local cluster under load: a release, a missing image, a broken migration, a service that doesn't start, and going back to an earlier commit. No redirect fails and no click is lost
- [x] 4.4 Checks of charts, scripts and Terraform on GitHub, without access to any environment
- [x] 4.5 Release workflow, started only by hand: show the changes, wait for the approval, release them. It refuses to run if the approval isn't set up
- [x] 4.6 Two SSH keys that can only show changes, or only release. Test that they open no shell, forward no port and run nothing else, that a release survives a lost connection, and that no secret or address is in the output
- [ ] 4.7 Work with a private repository and private images: a token for the images, a read-only key of each server for the code, and a second start instead of GitHub's approval. *Made and tested without GitHub's side; try it in 5.6 (images) and 6.6 (releases)*

## 5. Servers, network and monitoring

- [x] 5.1 Terraform for load balancers (their checks ask port 10256 of the servers), buckets with their rules for browsers, the separate project for backups, and DNS, with protection against deletion. It is applied by hand
- [x] 5.2 A script that prepares a server and joins it to the cluster: updates, mirrored disks checked, firewall, encryption between servers, k3s without its own load balancer and with port 10256 open for ours, etcd snapshots, `release/install.sh`, and the key of the secrets in `/etc/shortas/age.key`. A lost server gets no more connections after 40 seconds and is given up a minute later, and the cluster's DNS runs on every server. A second run changes nothing
- [x] 5.3 Backups of PostgreSQL, MongoDB, ClickHouse, images and etcd, and the commands to restore each. ClickHouse's restore script fails with replicated tables: it has to create the replicated database first, restore with `allow_different_database_def`, and count `ReplicatedMergeTree` without `FINAL`. Check that nothing in the bucket, deleted files included, gets older than 14 days
- [ ] 5.4 Prometheus, Alertmanager, Grafana and Loki with the alerts of the design. Trigger each alert once. *Done except for the load balancers and the disks (`LoadBalancerFull`, `LoadBalancerMissesServer`, `DiskFailing`), which only exist at Hetzner. Their rules are tested with made-up numbers; trigger them in 5.6 or 6.1*
- [x] 5.5 Runbook: every alert, growing, replacing a server, restoring, rebuilding, upgrading, and the sessions, streams and queues that are not backed up
- [ ] 5.6 Rehearse on cloud servers paid by the hour, if any can be ordered: one server, two more under load, then switch one off. This costs a little, so ask the maintainer first

## 6. Stage 1: the first server

The maintainer orders the server in Hetzner's Robot, not in the Console, which only sells cloud servers. They also create the Hetzner projects and keys, the two environments on GitHub limited to `main`, the token for the images, and allow the key of each server to read the repository. Before the repository becomes private, GitHub's Team plan is needed for the environments.

- [ ] 6.1 Set up the server after the trial of `replicated-click-stream`. Measure from which address the load balancers connect, and scan all ports from outside
- [ ] 6.2 Release to it, without public DNS. Check a link, a custom domain with a certificate of Let's Encrypt's staging service, a conversion, sign-in, an email, and that the visitor's address is right
- [ ] 6.3 Rebuild from the backups alone in an empty cluster, and record how long it takes
- [ ] 6.4 Measure one copy of Click Router and Click Tracker's memory while it catches up, and correct the limits and copies
- [ ] 6.5 The spike to 10,000 clicks per second, and an hour without ClickHouse: no click is lost
- [ ] 6.6 From GitHub: a release under load, one with a broken migration, and one that doesn't become healthy
- [ ] 6.7 Switch everything off: the service outside reports it within 5 minutes

## 7. Going public

- [ ] 7.1 Go through "Before going live" in the deployment docs, with the name for customers' domains decided
- [ ] 7.2 Point DNS at the load balancers, and check from outside. Only free users may come
- [ ] 7.3 Replace the files in `infra/hetzner`, and update the pages on deployment, architecture and the admin panel

## 8. Stage 2: three servers, before the first paying customer

- [ ] 8.1 Order two more servers of the same kind in the same location, and join both
- [ ] 8.2 Spread the databases, streams and queues one at a time, under load, following the runbook. Short links stay online
- [ ] 8.3 Repeat the spike, and an hour without both copies of ClickHouse
- [ ] 8.4 Switch off each server in turn under load: redirects are back within 1 minute, the rest within 10, and nothing is lost that the specification protects
- [ ] 8.5 Rebuild in the second location from backups alone
- [ ] 8.6 Decide whether one copy of the backups also goes to another provider
