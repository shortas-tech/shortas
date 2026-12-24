# Tasks

## 1. Database setup

- [ ] 1.1 Add the `db-setup` image to `.github/images.json`, with the ClickHouse migrations and the Postgres user script. Verify against local databases that running it twice changes nothing the second time, and that a broken migration exits with an error.
- [ ] 1.2 Define its one-off task and role. Verify in `dev` that it succeeds and that no service role can read the administrator's secret.

## 2. Releases

- [ ] 2.1 Copy a commit's images from GHCR to ECR, with fixed tags. Verify that image digests match, and that a commit without images stops the release before any change.
- [ ] 2.2 Write the site publishing step. Verify in `dev` the cache headers, that a tab opened before a release still loads its files, and that `env.js` is untouched.
- [ ] 2.3 Write `release.sh` with the steps in the design. Verify in `dev` a release, a repeated release that changes nothing, and a return to the previous commit.
- [ ] 2.4 Test failures in `dev`: a broken migration, and a Management API image that does not become healthy. Verify that the previous versions keep serving and that the release reports the cause.
- [ ] 2.5 Add the GitHub workflow with one role per environment and approval for `prod`. Verify a release to `dev` from GitHub, and that the role cannot change the `platform` resources.
- [ ] 2.6 Remove the four replaced scripts, and update the deployment and admin panel docs. Verify by releasing to `dev` from the docs alone.

## 3. Logs, metrics and alarms

- [ ] 3.1 Set log retention, and check the logs of all services for secret values. Verify that a stopped task's logs can be searched.
- [ ] 3.2 Add the metrics container and the list of metrics. Verify that each listed metric appears in CloudWatch and that no per-link label does.
- [ ] 3.3 Add the alarms and the SNS topic. Verify by triggering each one in `dev`, or for limits by lowering its threshold, and by confirming that it notifies and returns to normal.
- [ ] 3.4 Add the CloudWatch dashboard and a runbook entry for every alarm. Verify that each alarm's description links to its entry.

## 4. Backups and restores

- [ ] 4.1 Let the ClickHouse backup and restore scripts use a role, use them on the instance, and remove the Glacier rule. Verify that they still work with access keys as Hetzner uses them.
- [ ] 4.2 Report backup success and add the overdue alarm. Verify by disabling the backup in `dev`.
- [ ] 4.3 Restore the newest and the oldest ClickHouse backup in `dev`, including rows from the cold volume. Verify that row counts match and record the time taken in the runbook.
- [ ] 4.4 Restore Aurora and one DynamoDB table to a point in time in `dev`. Verify that a deleted row is back, and write the steps into the runbook.

## 5. Whole system on AWS

- [ ] 5.1 Send 50,000 clicks to `dev` while the tracker and aggregator are killed and restarted, and again while a stream changes its shards. Verify that every click is stored.
- [ ] 5.2 Stop ClickHouse in `dev` for an hour while clicks arrive. Verify that links keep redirecting, the alarm fires, and all clicks are stored afterwards.
- [ ] 5.3 Test the main customer steps in `dev`: sign up, invite by email, create a link with a QR code, add a custom domain, report a conversion, subscribe in Polar's sandbox. Verify each, and record the results here.
- [ ] 5.4 Review WAF's counted requests in `dev`, exclude false matches and turn on blocking. Verify that creating links with unusual destination URLs still works.

## 6. Go-live checklist

- [ ] 6.1 Write the checklist in the AWS runbook: SES out of its sandbox, Let's Encrypt's production directory, AWS quotas for fixed addresses and tasks, verified email required for custom domains, alarm recipients confirmed, and restores tested. List the later move to Web Risk as a known follow-up, not a condition. Verify that each item names how it is checked.
- [ ] 6.2 Create `prod`, release the commit tested in `dev`, and go through the checklist. Verify that the maintainer has signed off every item here before public DNS is changed.

## 7. Sign-in design

- [ ] 7.1 Agree on the design of the Cognito sign-in pages with the maintainer: whether they follow the Keycloak themes in `infra/custom/keycloak`, whether the admin panel looks different, and whether they move from the `amazoncognito.com` address to `auth.<domain>`.
- [ ] 7.2 Move the user pool domain to Cognito's managed login pages, and add their branding for the dashboard and the admin panel to Terraform. Verify in `dev` signing up, signing in, a wrong password, resetting a password and MFA, on desktop and mobile widths.
- [ ] 7.3 Give the emails Cognito sends (verification code, password reset) the look of our other emails, sent from our own address through SES. Verify that each arrives and reads correctly.

## 8. Scaling

Today only four services scale, on CPU, and only in `prod`: see "Operate" in the AWS runbook.

- [ ] 8.1 Agree on the load `prod` must handle and on the highest number of tasks, which also caps the cost.
- [ ] 8.2 Scale Click Router on connections as well as CPU, and the Management API on requests per task. Scale out fast and in slowly. Verify in `dev` with a load test that tasks are added before redirects slow down, and removed afterwards without dropped connections.
- [ ] 8.3 Decide what scales the single-task services when they fall behind: a larger task, or sharing Kinesis shards between several readers, which needs code. Verify the highest click rate one Click Tracker and one Click Aggregator keep up with.
- [ ] 8.4 Add alarms for what does not scale by itself: Redis, the broker, OpenSearch and ClickHouse close to their limits, and services at their highest number of tasks. Verify each by lowering its threshold.
