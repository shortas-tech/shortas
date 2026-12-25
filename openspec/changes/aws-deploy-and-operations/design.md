# Design

## Context

- `docker-publish.yml` already publishes every image to GHCR for every commit on `main`. The AWS script builds them again and pushes changeable tags.
- `redirect/click-aggregator-api/scripts` has migration, backup and restore scripts for ClickHouse. The AWS instance has its own copy of the backup logic, and the restore script accepts only access keys.
- The backup bucket moves files to Glacier after 30 days. Incremental backups need the full backup of their week, so an archived one cannot be restored at once.
- The Management API applies its own Postgres migrations at startup.

## Goals / Non-Goals

**Goals:**
- One way to release, the same from a laptop and from GitHub.
- Few alarms, each with a runbook entry that says what to do.

**Non-Goals:**
- Zero-downtime updates for the single-task readers. Clicks wait in the stream.
- Tracing.

## Decisions

### 1. Release steps

`infra/aws/scripts/release.sh <env> <commit>`:

1. Check that all images of the commit exist in GHCR.
2. Show what the `services` Terraform root changes with the commit as image tag, and wait for a yes. Terraform and templates are the commit's, not the working copy's.
3. Copy the images to ECR without rebuilding. ECR tags cannot be changed.
4. Run the database setup task with the commit's version and wait for it.
5. Apply the plan from step 2 and wait until every service runs its new version. ECS restores the previous version of a service that does not become healthy, so "stable" alone would hide a failure.
6. Copy the notification templates, then publish the sites.
7. Check the public addresses and print the versions.

Sites come last, because a new dashboard may need the new API. The ECS cluster belongs to `platform`, because step 4 needs it before the services change. If step 5 fails, services that were already updated stay on the new version; the runbook's answer is to release the previous commit.

*Alternative:* updating ECS directly with new image tags. Terraform would then report differences after every release.

### 2. One image for database setup

`db-setup` holds the Postgres and ClickHouse clients, the ClickHouse migrations with their existing script, and an idempotent script that creates the Postgres users from their secrets. It runs as a one-off ECS task in the backend. Tables are created by the Management API, so rights on new ones are given in a second run after the services are healthy; the first run reports whether that is needed. Only this task and the operators' role can read the Postgres administrator's secret.

Postgres migrations stay in the Management API.

### 3. Site publishing

Site files are taken from the commit's `dashboard`, `admin` and `landing` images, so AWS and Hetzner serve the same build. Files with content hashes are uploaded first and cached for a year; `index.html` is uploaded last and not cached; icons and the manifest are cached for a day. Old hashed files are kept for 30 days, so open tabs keep working. `env.js` in the image is skipped, because Terraform owns it.

### 4. Access from GitHub

The workflow starts by hand only and signs in to AWS with GitHub's identity token. Each environment has two roles, each limited to this repository and one GitHub environment: `<env>-plan` can only look, and `<env>` releases. `prod` requires a reviewer, and the workflow refuses to run if none is set. After the approval the plan is made again, and the release stops if it is not the approved one.

The repository is public, so workflow logs and artifacts are too. The plan is therefore never uploaded, changed settings are named without values, and services' output is not shown. Terraform's `platform` state holds every generated password, so the `services` root reads `<env>/platform.json` instead, which has none, and the GitHub roles cannot read that state. `platform` changes are applied by an operator, not by the workflow, because they can touch databases.

### 5. Metrics

A CloudWatch agent container beside each service that exposes Prometheus metrics (Click Router, Click Tracker, Click Aggregator, Conversion Attributor) sends a short list of them to CloudWatch. Only listed metrics are sent, without per-link labels, because each combination is billed.

The container writes to CloudWatch Logs, which makes the metrics. That needs no new endpoint or port. A counter arrives as its increase per minute, summed over its labels. The container has the service's role, so the service may write to that one log group too. It isn't essential: a service keeps running without it. Its image is copied to ECR like Safe Browsing's.

*Alternative:* managed Prometheus and Grafana. They are closer to Hetzner's setup but add two services for about 15 metrics.

### 6. Alarms

| Alarm | Signal |
|---|---|
| Clicks dropped | `clicks_dropped_total` rises |
| Reader behind | oldest unread record older than 5 minutes |
| Reader stopped | no lease is held for 5 minutes, or its metrics are missing |
| Public address down | outside checks of a test link, the API and the dashboard |
| Service unstable | running tasks below the wanted number for 5 minutes (Container Insights) |
| API errors | more than 5% of requests, and at least 5 in 5 minutes |
| Store limits | Aurora capacity and connections (its disk grows by itself); broker memory and disk; Redis memory and CPU; search disk and health |
| ClickHouse | instance check, disk, memory, inserts that keep failing |
| Certificate failures | a failed order, or a certificate within 14 days of expiry |
| Notifications stuck | messages in the dead-letter queue |
| Backup overdue | the last success is more than 26 hours old, or its age is not reported |

All go to one SNS topic per environment. Recipients are subscribed by hand, because the repository is public. Alarms of services belong to the `services` root and start with `shortas-<env>-services-`, the only ones a release may change; the others belong to `platform`. Certificate alarms count two log lines of Cert Bot, which has no metrics. "Reader behind" uses lag, not Kinesis's own iterator age alone, because that also stays low when nothing reads.

### 7. Backups

- **ClickHouse:** the instance runs the repository's script instead of its own copy. Without keys, the script uses the instance's role. The instance reports the age of the last successful backup every hour: CloudWatch would notice a missing daily signal late, because it keeps an alarm OK while an older good value is in its sight. A backup that was cut off is never built on; before, one made every following night fail until Sunday. There is no Glacier rule; four weekly chains are kept, as on Hetzner.
- **Postgres:** Aurora's point-in-time recovery, 14 days in `prod` and 3 in `dev`.
- **DynamoDB:** point-in-time recovery on every table except stream positions.
- **Cert Bot's account key:** a daily AWS Backup of its volume. No alarm: without the key Cert Bot makes a new account.

### 8. Safe Browsing for now

AWS launches with the same Safe Browsing lookup service as the other environments. Moving to Google Web Risk is deferred by the maintainer and will be its own change. Google limits the Safe Browsing API to non-commercial use, so the runbook lists this as a known follow-up; it does not block go-live. Route Verifier only needs a lookup address, so the later move replaces one container.

### 9. Capacity

`prod` must handle 2,000 clicks per second on average, about 5 billion a month, and 40,000 at peak. The current setup does not:

| Part | Today | Why it is not enough |
|---|---|---|
| Click Tracker | one task | 2,050 clicks per second on a core of a development computer, and 18,600 after the change of 2026-12-24. An AWS vCPU is slower: not measured yet. |
| Kinesis | on demand, starting at 4 MB/s | It grows to double its earlier peak. A sudden twentyfold rise is refused for minutes. |
| Click Router | 3 to 20 tasks of 1 vCPU | About 2,000 new HTTPS visitors per second and vCPU on a development computer, measured 2026-12-24 with one new connection per click, after TLS moved from `ring` to `aws-lc` (900 before). Nearly all of the time is still the TLS handshake. An AWS vCPU is probably slower. Each task keeps 20,000 clicks while Kinesis refuses them and then drops new ones. |
| Click Aggregator | one task | Not measured. |
| ClickHouse | one instance, 500 GB for 30 days | Not measured. 5 billion rows a month probably need more disk. |

Redirects and accepting clicks must keep up with the peak. Statistics may fall behind and catch up (decided 2026-12-24), because Kinesis keeps clicks for 7 days.

Peaks last about two hours a day. Two hours at 40,000 are 288 million clicks, more than a whole day at 2,000 (173 million). A day with a full peak is therefore about 446 million clicks, or 5,200 per second on average, and 13 billion a month if every day has one. The readers and ClickHouse must be sized for that, not for 2,000:

| Clicks stored per second | Behind after a two-hour peak | Caught up after |
|---|---|---|
| 5,000 | 252 million clicks | 23 hours: never, with a peak every day |
| 10,000 | 216 million | 7.5 hours |
| 20,000 | 144 million | 2.2 hours |

The target is 10,000 per second, with 20,000 reached by adding tasks.

## Risks / Trade-offs

- [A release fails halfway, leaving mixed versions] → Services must accept their neighbors' previous version, which rolling updates already require. The runbook releases the previous commit.
- [Analytics migrations cannot be undone] → They add and do not remove. The runbook takes a backup before one that rewrites data.
- [Too many alarms get ignored] → Every alarm runs in `dev` for a week before `prod`.
- [The GitHub role is powerful: it can run tasks as any service, and so reach their data] → Limited per environment, no `platform` access, `prod` behind approval.

## Migration Plan

1. Release to `dev`, then run the failure and restore checks.
2. Create `prod` and release the same commit.
3. Go through the go-live checklist.
4. Point public DNS at AWS.

Shortas has no production environment yet, so `prod` starts empty and there is no data to move. Before customers arrive, rollback is releasing the previous commit or recreating the environment.
