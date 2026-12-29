# Tasks

## 1. Database setup

- [x] 1.1 Add the `db-setup` image to `.github/images.json`, with the ClickHouse migrations and the Postgres user script. Verify against local databases that running it twice changes nothing the second time, and that a broken migration exits with an error.
  - 2026-12-25: verified with PostgreSQL 15 as a non-superuser and the API's real schema, and ClickHouse 26.8. Billing Sync's user had no rights in the previous runbook; it now has those its statements need.
- [x] 1.2 Define its one-off task and role. Verify in `dev` that it succeeds and that no service role can read the administrator's secret.
  - 2026-12-25: verified in `dev`. Only the role that starts the setup task can read the administrator's secret.

## 2. Releases

- [x] 2.1 Copy a commit's images from GHCR to ECR, with fixed tags. Verify that image digests match, and that a commit without images stops the release before any change.
  - 2026-12-25: written. A copy between two registries keeps its digest, and a missing image stops the release before any change. In `dev`, the digests of all 15 images of ours are the published ones.
- [ ] 2.2 Write the site publishing step. Verify in `dev` the cache headers, that a tab opened before a release still loads its files, and that `env.js` is untouched.
  - 2026-12-25: written. Tried with the real dashboard images against MinIO: first release, repeat, going back, and removal after 30 days. In `dev`, the pages, `env.js` and versioned files have the right cache headers. Open: an old tab after a second release.
- [ ] 2.3 Write `release.sh` with the steps in the design. Verify in `dev` a release, a repeated release that changes nothing, and a return to the previous commit.
  - 2026-12-25: written, with tests against stand-ins for AWS that also run in CI. The first release to `dev` succeeded.
  - 2026-12-29, in `dev`: going back one commit took 11 minutes. About 360 requests each to a link, the API and the dashboard were all answered correctly meanwhile. A repeated release was only planned: no changes. Open: running it, and a release with changes going forward.
- [ ] 2.4 Test failures in `dev`: a broken migration, and a Management API image that does not become healthy. Verify that the previous versions keep serving and that the release reports the cause.
  - 2026-12-25: both failures are covered by the tests against stand-ins. In `dev`, ECS put back the working version of Route Icon Worker after three failed starts, in two and a half minutes; the old one kept running. Open: both failures through a real release.
- [ ] 2.5 Add the GitHub workflow with one role per environment and approval for `prod`. Verify a release to `dev` from GitHub, and that the role cannot change the `platform` resources.
  - 2026-12-25: workflow and roles written, and tested with AWS mocked. Open: the GitHub environments, `bootstrap` and a release to `dev`.
- [ ] 2.6 Remove the four replaced scripts, and update the deployment and admin panel docs. Verify by releasing to `dev` from the docs alone.
  - 2026-12-25: scripts removed and docs updated. Open: releasing to `dev` from the docs alone.

## 3. Logs, metrics and alarms

- [ ] 3.1 Set log retention, and check the logs of all services for secret values. Verify that a stopped task's logs can be searched.
  - 2026-12-25: 14 days in `dev`, 90 in `prod`; colour codes turned off. Reading the code found no log line with a password, key or token of ours. None of the 10 secret values compared were in `dev`'s logs. Open: a stopped task's logs.
- [ ] 3.2 Add the metrics container and the list of metrics. Verify that each listed metric appears in CloudWatch and that no per-link label does.
  - 2026-12-25: written. The agent was run locally with the container settings from Terraform against a stand-in for CloudWatch Logs: listed metrics arrive with the service as their only dimension, others don't, and counters arrive as increases. 33 MB of memory. In `dev`, metrics arrive with the service as their only dimension. Click Router counted requests twice (#54). Open: comparing the whole list.
- [ ] 3.3 Add the alarms and the SNS topic. Verify by triggering each one in `dev`, or for limits by lowering its threshold, and by confirming that it notifies and returns to normal.
  - 2026-12-25: written, except the backup alarm (4.2). Tested with AWS mocked only. Open: every other alarm in `dev`, and an email for one that goes off. Stopping Conversion Attributor in `dev` set off both of its alarms after 6 minutes. Look closely at the metric names and dimensions of RabbitMQ, OpenSearch and Container Insights.
- [ ] 3.4 Add the CloudWatch dashboard and a runbook entry for every alarm. Verify that each alarm's description links to its entry.
  - 2026-12-25: written, and a test checks that every alarm has an entry. In `dev`, all links are right; only the automatic recovery of ClickHouse has none. Open: the dashboard.

## 4. Backups and restores

- [x] 4.1 Let the ClickHouse backup and restore scripts use a role, use them on the instance, and remove the Glacier rule. Verify that they still work with access keys as Hetzner uses them.
  - 2026-12-25: done and tested locally with ClickHouse 26.8 and S3-compatible storage, using the instance's start script as Terraform renders it: full and incremental backups with a role and with keys, restores, cleaning up, and backups that were cut off. The Glacier rule was already gone. In `dev`, a backup and a restore with the role succeeded.
- [ ] 4.2 Report backup success and add the overdue alarm. Verify by disabling the backup in `dev`.
  - 2026-12-25: written; a failed backup leaves the reported age alone. Open: the alarm in `dev`.
- [ ] 4.3 Restore the newest and the oldest ClickHouse backup in `dev`, including rows from the cold volume. Verify that row counts match and record the time taken in the runbook.
  - 2026-12-25: steps are in the runbook. Locally, a restore had the same row counts, with rows from the cold volume. In `dev`, the first backup was restored in 7 seconds with equal row counts (30,003 clicks). Open: the oldest of several, and cold rows.
- [ ] 4.4 Restore Aurora and one DynamoDB table to a point in time in `dev`. Verify that a deleted row is back, and write the steps into the runbook.
  - 2026-12-25: steps are in the runbook. In `dev`, copies of PostgreSQL and the routes table from 10 minutes earlier were equal to the live data. Open: bringing back a deleted row, and replacing a whole lost PostgreSQL cluster.

## 5. Whole system on AWS

- [ ] 5.1 Send 50,000 clicks to `dev` while the tracker and aggregator are killed and restarted, and again while a stream changes its shards. Verify that every click is stored.
  - 2026-12-29, in `dev`: twice 50,000 clicks at 800 a second, while Click Tracker was stopped twice and Click Aggregator once. All were stored exactly once. One Click Router task used at most 23% of its CPU. Open: killing the services without letting them finish, and changing a stream's shards.
- [ ] 5.2 Stop ClickHouse in `dev` for an hour while clicks arrive. Verify that links keep redirecting, the alarm fires, and all clicks are stored afterwards.
- [ ] 5.3 Test the main customer steps in `dev`: sign up, invite by email, create a link with a QR code, add a custom domain, report a conversion, subscribe in Polar's sandbox. Verify each, and record the results here.
- [ ] 5.4 Review WAF's counted requests in `dev`, exclude false matches and turn on blocking. Verify that creating links with unusual destination URLs still works.

## 6. Go-live checklist

- [ ] 6.1 Write the checklist in the AWS runbook: SES out of its sandbox, Let's Encrypt's production directory, AWS quotas for fixed addresses and tasks, verified email required for custom domains, alarm recipients confirmed, and restores tested. List the later move to Web Risk as a known follow-up, not a condition. Verify that each item names how it is checked.
- [ ] 6.2 Create `prod`, release the commit tested in `dev`, and go through the checklist. Verify that the maintainer has signed off every item here before public DNS is changed.

## 7. Sign-in design

- [x] 7.1 Choose one of the mockups of the sign-in pages with the maintainer. Decided 2026-12-24: the "Ledger" mockup, a new design instead of the Keycloak themes, at an address of its own, `auth.<domain>`.
- [ ] 7.2 Put sign-in at `auth.<domain>`, on Cognito's managed login pages. Verify in `dev` signing in to and out of both apps there.
  - 2026-12-24: built and tested without AWS. Cognito refuses the address until the domain has a public record, so `prod` uses Cognito's own address until `publish_dns` is on. Everyone signed in at that moment has to sign in again.
  - 2026-12-29: signing in to the dashboard at `auth.dev.shortas.com` works. Open: the admin panel.
- [ ] 7.3 Add the chosen design to Terraform as a style for the dashboard and one for the admin panel. Verify in `dev` signing up, signing in, a wrong password, resetting a password and MFA, in light and dark, on desktop and mobile widths.
  - 2026-12-24: seen on Cognito with a temporary user pool: signing in, an error, signing up and a forgotten password, light and dark. Still to verify in `dev`: the pages for codes and MFA, and the flows themselves. The thick line is the form's background image, since logos may be at most four times as wide as high. Cognito has no settings for the thin lines, so they are left out. A change takes a few minutes to show. The admin page also shows "Create an account", because sign-up is switched on for the whole user pool; only members of `admin` get in.
  - 2026-12-29, in `dev`: signing up, signing in and resetting a password work. The dashboard's menu showed Cognito's internal ID (#103). Open: MFA, and dark and mobile.
- [ ] 7.4 Give the emails Cognito sends (verification code, password reset) the look of our other emails, sent from our own address through SES. Verify that each arrives and reads correctly.

## 8. Scaling

Decided 2026-12-24: `prod` handles 2,000 clicks per second on average and scales to 40,000. See "Capacity" in the design.

- [ ] 8.1 Agree with the maintainer on the monthly cost, once 8.2 gives numbers. Decided 2026-12-24: redirects come first and statistics may fall behind during a peak. Peaks last about two hours a day.
- [ ] 8.2 Measure one task of each service on AWS: Click Router, Click Tracker, Click Aggregator, and ClickHouse's inserts and disk use per million clicks. Record the numbers in the design and work out the sizes from them.
- [ ] 8.3 Make Click Tracker faster: remember the result for browsers seen before, look up sessions side by side, and use all processors. Verify that results are the same as before and that one task keeps up with the average with room to spare.
  - 2026-12-24: written. On one core of a development computer, with a real Redis and a stand-in for Kinesis that answers in 15 ms, 2,050 clicks per second became 18,600. More processors do not help further: batches are published one call after another. To measure on AWS (8.2) before this is done. Clicks of one visitor on a link are now tracked in order, which they were not before.
- [x] 8.3a Use `aws-lc` for Click Router's TLS connections, and remember known browsers there too. Verify that certificate selection still passes its tests, that the image builds, and that one vCPU serves at least twice as many new HTTPS visitors as before.
  - 2026-12-24: on 2 vCPUs of a development computer, 1,755 new HTTPS visitors per second became 4,063, and 1,630 became 3,968 for links that track conversions. TLS 1.2 and 1.3 and HTTP/1.1 and 2 work with the built image.
- [ ] 8.4 Let several Click Trackers, and Click Aggregators if the measurements ask for it, share a stream's shards, with a lease per shard instead of per stream. Verify that every click is stored while tasks are added, removed and killed.
- [ ] 8.5 Give the streams enough capacity for a peak before it comes. Verify that a jump from 2,000 to 40,000 clicks per second drops none.
- [ ] 8.6 Scale Click Router on connections as well as CPU, the readers on how far they are behind, and the Management API on requests per task. Scale out fast and in slowly. Verify with a load test that redirects stay fast during the jump, and that tasks are removed afterwards without dropped connections.
- [ ] 8.7 Size ClickHouse, Redis and DynamoDB for the average and the peak, and add alarms for what does not scale by itself and for services at their highest number of tasks. Verify each by lowering its threshold.
- [ ] 8.8 Run 2,000 clicks per second for an hour and then 40,000 for two hours against the full setup. Verify that every click is stored exactly as often as it was sent, allowing for documented duplicates, and record the cost.
