# AWS runbook

What to do when an alarm goes off. Every alarm links to its entry here. How to create, release, change and delete an environment is in [`infra/aws/terraform`](https://github.com/shortas-tech/shortas/blob/main/infra/aws/terraform/README.md).

An alarm's name starts with its environment, such as `shortas-prod-api-errors`. You get one message when it starts and one when it is over: nobody has to reset it.

## First look

```bash
export ENVIRONMENT=dev AWS_REGION=us-east-1

# What is wrong right now
aws cloudwatch describe-alarms --alarm-name-prefix shortas-$ENVIRONMENT- --state-value ALARM \
  --query 'MetricAlarms[].[AlarmName,StateUpdatedTimestamp]' --output table

# What a service writes, and what it wrote before it stopped
aws logs tail /shortas/$ENVIRONMENT/<service> --since 30m
aws logs tail /shortas/$ENVIRONMENT/<service> --since 1h --filter-pattern ERROR
```

The dashboard `shortas-<environment>` in CloudWatch shows clicks, readers, services and stores on one page.

**Most important first:** redirects, then accepting clicks, then the dashboard and API, then statistics. Statistics may fall behind: clicks wait in Kinesis for 7 days.

**If it began with a release,** release the previous commit: see [Release](https://github.com/shortas-tech/shortas/blob/main/infra/aws/terraform/README.md#release).

## Public address down

An address didn't answer three checks in a row from several places in the world.

- **`address-router-<zone>`:** one of Click Router's addresses. Every link domain points at all of them, so some visitors fail. Look at `click-router` first: `aws ecs describe-services --cluster shortas-$ENVIRONMENT --services click-router --query 'services[0].events[:5].message'`. If its tasks are healthy, look at the load balancer's targets, and at the [AWS Health Dashboard](https://health.aws.amazon.com/) for the zone.
- **`address-link`:** the test link. If the `router` alarms are quiet, Click Router accepts connections but doesn't answer correctly: look at its logs for DynamoDB and certificate errors, and check that nobody deleted the link.
- **`address-api`:** see [API errors](#api-errors) and [Service unstable](#service-unstable).
- **`address-dashboard`:** CloudFront or its bucket. Publishing the sites again is part of every release.

If all of them fail at once, check that the domain still resolves.

## Clicks dropped

Click Router keeps 100,000 clicks per task while Kinesis refuses them, then drops new ones. Dropped clicks are lost. Visitors were still redirected.

1. On the dashboard, look at "Clicks lost or late to Kinesis". If Kinesis refuses clicks, there are more than the stream takes. On-demand streams, as in `prod`, double by themselves within minutes. With fixed shards, as in `dev`, raise `kinesis_shards` and apply the platform.
2. If Kinesis refuses nothing, Click Router can't reach it: look for errors in its logs.
3. If a peak is expected, raise the stream's capacity before it comes.

## Reader stopped

A reader hasn't held its place in the stream for 5 minutes, or its metrics are missing. The readers are Click Tracker, Click Aggregator and Conversion Attributor. Nothing is lost for 7 days, but statistics stand still.

1. Is a task running? If not, see [Service unstable](#service-unstable).
2. If one is running, its logs say why it can't read. `Reading the stream failed` names the cause. After a crash, a new task waits up to a minute for the old one's place.
3. If the logs look normal and the dashboard shows no data for it, only the metrics container failed. Its own output is in the same log group, in streams that start with `metrics/`. Restart the service:

   ```bash
   aws ecs update-service --cluster shortas-$ENVIRONMENT --service <service> --force-new-deployment
   ```

## Reader behind

The oldest unread click is more than 5 minutes old.

- **During or after a peak** this is expected. Watch on the dashboard that the line falls again.
- **If it keeps rising,** the reader is slower than what arrives. For Click Aggregator, check [Clicks not stored](#clicks-not-stored) first. Then look at the reader's CPU: near 100%, give it more in `sizes` in `environments/<env>/services/main.tf`, and release. Never run two tasks of a reader.
- **At 6 days** clicks are about to be lost. Raise `retention_period` in `modules/platform/stores.tf` and apply the platform: Kinesis can keep them for up to a year.

## Clicks not stored

Click Aggregator can't insert into ClickHouse. It keeps trying, and nothing is lost for 7 days.

1. Its logs name the reason after `Storing clicks failed`.
2. No connection: see [ClickHouse down](#clickhouse-down).
3. Too many parts, no space or no memory: see [ClickHouse near its limits](#clickhouse-near-its-limits).
4. An unknown table or column: the database changes of the release are missing. Release the commit again.

## Service unstable

A service has had fewer tasks than it should for 5 minutes. ECS keeps trying to start more.

```bash
aws ecs describe-services --cluster shortas-$ENVIRONMENT --services <service> \
  --query 'services[0].events[:8].message' --output table
# Why its last tasks stopped
aws ecs describe-tasks --cluster shortas-$ENVIRONMENT --tasks \
  $(aws ecs list-tasks --cluster shortas-$ENVIRONMENT --service-name <service> --desired-status STOPPED --query 'taskArns' --output text) \
  --query 'tasks[].[stoppedReason,containers[].[name,exitCode,reason]]'
```

- **`missing settings: set ...` in its logs:** a variable is missing. See [AWS settings](aws-settings.md).
- **`OutOfMemory`:** raise its memory in `sizes`.
- **`ResourceInitializationError`:** ECS couldn't read a secret or pull the image. The rest of the message names it.
- **No capacity,** in `dev`: its backend services run on spare capacity. Wait, or set `spot_workers = false`.

## API errors

More than 5% of the requests to the Management API fail, and at least 5 in 5 minutes. The dashboard and customers' own integrations are affected; links aren't.

1. Look for `ERROR` in the logs of `api`.
2. Ask the API what it can't reach: `curl -s https://api.<domain>/health/dependencies`.
3. Connection errors to PostgreSQL, RabbitMQ or OpenSearch: see their entries below. Errors from an internal API: see that service's logs.

## Database near its limits

- **Capacity:** PostgreSQL has almost reached `database_max_capacity`. Find the slow queries under RDS → Performance Insights. If the load is real, raise it in `environments/<env>/platform/main.tf` and apply. A higher limit of connections only follows after a restart.
- **Connections:** usually a service that opens connections and doesn't return them, or too many tasks. Performance Insights shows them by user.

The disk isn't watched, because Aurora's grows by itself.

## Redis near its limits

It holds visitors' sessions for Click Tracker, each for an hour. When it is full, it drops the oldest, and returning visitors are counted as new.

Without Redis, clicks are still stored, but without a session, so Sessions is too low for that time. `tracker_sessions_total{outcome="unavailable"}` counts them, and `tracker_session_store_paused` is 1. Sessions return by themselves within 10 seconds. Only a Click Tracker that starts needs Redis: until it is there, it stops with an error, and clicks wait in the stream.

Redis doesn't grow by itself. Choose a larger `cache_node` in `environments/<env>/platform/main.tf` and apply. In `prod` the change waits for the next maintenance window, unless you apply it at once in the ElastiCache console.

## RabbitMQ near its limits

At its limit RabbitMQ stops accepting messages. New links then still work, but icons, certificates, checks and emails wait.

Usually a queue isn't being read. "RabbitMQ: waiting messages" on the dashboard shows how many wait; the broker's page in the Amazon MQ console has a chart per queue. Bring the service that reads the queue back: see [Service unstable](#service-unstable). If the load is real, choose a larger `broker_instance` and apply. The broker restarts for that.

## Notifications stuck

An email failed several times and was put into `notifications.dead`. Nothing reads that queue: the alarm lasts until it is empty.

1. The logs of `notification-worker` have the reason. Common ones: SES is still in its sandbox and the receiver isn't verified, the receiver's address doesn't exist, or a template is missing.
2. Solve it. Invitations can be sent again from the dashboard.
3. Empty the queue. RabbitMQ can only be reached from inside the backend, so in `dev` open a shell in a backend task. `prod` allows no shells in tasks: there, use ClickHouse's instance with a temporary rule that lets it connect to the broker, and remove the rule afterwards.

## OpenSearch near its limits

It is only used to search routes in the dashboard. Links don't depend on it.

- **Disk:** raise `search_volume_gb` in `environments/<env>/platform/main.tf` and apply. It works during the change.
- **Red:** part of the data is missing. In `dev`, with one node, this happens after a failure of the node; it usually recovers within minutes. If it doesn't, delete the index `routes`. The Management API fills a new one by itself, within minutes.

## ClickHouse down

Links keep redirecting, clicks wait in Kinesis for 7 days, and statistics don't load.

1. AWS moves the instance to other hardware by itself if that is the cause. Give it 10 minutes.
2. If it stays down, [renew the instance](https://github.com/shortas-tech/shortas/blob/main/infra/aws/terraform/README.md#renew-the-instance). The data is on a separate disk and stays.
3. If ClickHouse doesn't start on a healthy instance, open a shell on it and read `/var/log/clickhouse-server/clickhouse-server.err.log`.

The waiting clicks are stored by themselves afterwards. See that [Reader behind](#reader-behind) ends too.

## ClickHouse near its limits

- **Disk:** [make it larger](https://github.com/shortas-tech/shortas/blob/main/infra/aws/terraform/README.md#make-the-disk-larger), which needs no downtime. Clicks older than 30 days move to S3 by themselves. If the disk grew suddenly, check that this still works: `SELECT disk_name, formatReadableSize(sum(bytes_on_disk)) FROM system.parts WHERE active GROUP BY disk_name`.
- **Memory:** a heavy query, or an instance that is too small. `SELECT query, formatReadableSize(memory_usage) FROM system.processes ORDER BY memory_usage DESC` shows what runs. To change the size, see [Update ClickHouse or change the instance size](https://github.com/shortas-tech/shortas/blob/main/infra/aws/terraform/README.md#update-clickhouse-or-change-the-instance-size).

## Certificate failures

- **`certificate-failed`:** Cert Bot gave up on a domain. Its log names the domain and the reason:

  ```bash
  aws logs tail /shortas/$ENVIRONMENT/cert-bot --since 1d --filter-pattern '"Certificate order failed"'
  ```

  Most often the customer's domain doesn't point at us, or no longer does: then tell the customer. If many domains fail at once, the cause is ours: Let's Encrypt's [limits](https://letsencrypt.org/docs/rate-limits/) or [status](https://letsencrypt.status.io/), or Click Router doesn't serve the challenge.
- **`certificate-expiring`:** renewing has failed for more than two weeks. Search for `"Certificate expires soon"` in the same way. A domain that the customer moved away keeps this alarm on until its certificate has expired or is removed. The alarm ends up to a day after the last such line.

## Backup overdue

ClickHouse's last successful backup is more than 26 hours old, or the server no longer reports the age. Open a shell on the instance (see [Maintain ClickHouse](https://github.com/shortas-tech/shortas/blob/main/infra/aws/terraform/README.md#maintain-clickhouse)) and look at the reason:

```bash
sudo tail -20 /var/log/clickhouse-backup.log
sudo journalctl -t clickhouse-backup-age --since -4h      # if the age isn't reported
```

Solve it, then make a backup at once. The alarm ends within the hour.

```bash
sudo clickhouse-backup; sudo tail -3 /var/log/clickhouse-backup.log
```

## Restore data

Restore beside the live data, compare, and then copy back what is missing. That way a wrong restore harms nothing. All three were tried in `dev` on 2026-12-25, with very little data: ClickHouse took 7 seconds, DynamoDB about 4 minutes and PostgreSQL about 9. More data takes longer.

### ClickHouse

In a shell on the instance:

```bash
sudo clickhouse-restore                          # the newest backup, into the database shortas_restore_check
sudo clickhouse-restore 20261213/full            # or a given one
```

It prints the number of rows of every table, restored and live. The live tables normally have a few more. The disk needs room for all restored data, old clicks included. Copy back what is missing, then remove the copy:

```sql
INSERT INTO shortas.click_stream SELECT * FROM shortas_restore_check.click_stream
WHERE created >= '2026-12-01' AND id NOT IN (SELECT id FROM shortas.click_stream WHERE created >= '2026-12-01');
DROP DATABASE shortas_restore_check SYNC;
```

Inserting clicks also adds them to the statistics tables. If those still have the clicks, copy into the raw table only: detach the views first.

**After losing everything:** stop Click Aggregator and Conversion Attributor (`aws ecs update-service ... --desired-count 0`), remove the empty database that the release made with `DROP DATABASE shortas SYNC`, run `sudo RESTORE_DATABASE=shortas clickhouse-restore`, and start both again. They continue where they stopped, so clicks that arrived after the backup and were already stored then are missing.

### PostgreSQL

A restore always makes a new cluster. `<time>` is in UTC, such as `2026-12-25T10:00:00Z`.

```bash
export SOURCE=shortas-$ENVIRONMENT COPY=shortas-$ENVIRONMENT-restored
aws rds restore-db-cluster-to-point-in-time --source-db-cluster-identifier $SOURCE --db-cluster-identifier $COPY \
  --restore-to-time <time> --db-subnet-group-name $SOURCE \
  --vpc-security-group-ids $(aws rds describe-db-clusters --db-cluster-identifier $SOURCE --query 'DBClusters[0].VpcSecurityGroups[].VpcSecurityGroupId' --output text) \
  --serverless-v2-scaling-configuration MinCapacity=0.5,MaxCapacity=4
aws rds create-db-instance --db-instance-identifier $COPY-1 --db-cluster-identifier $COPY \
  --engine aurora-postgresql --db-instance-class db.serverless
aws rds wait db-instance-available --db-instance-identifier $COPY-1
aws rds modify-db-cluster --db-cluster-identifier $COPY --manage-master-user-password --apply-immediately
aws rds enable-http-endpoint --resource-arn $(aws rds describe-db-clusters --db-cluster-identifier $COPY --query 'DBClusters[0].DBClusterArn' --output text)
```

The new password and the endpoint take a minute or two. Read the lost rows with `aws rds-data execute-statement`, or in the RDS console's query editor, and insert them into the live cluster the same way. Then delete the copy, which costs money as long as it exists:

```bash
aws rds delete-db-instance --db-instance-identifier $COPY-1
aws rds delete-db-cluster --db-cluster-identifier $COPY --skip-final-snapshot
```

### DynamoDB

```bash
aws dynamodb restore-table-to-point-in-time --source-table-name shortas-$ENVIRONMENT-routes \
  --target-table-name shortas-$ENVIRONMENT-routes-restored --restore-date-time <time>
aws dynamodb wait table-exists --table-name shortas-$ENVIRONMENT-routes-restored
```

Copy the lost items back with `get-item` and `put-item`, then delete the copy with `aws dynamodb delete-table`. Click Router remembers routes, so a restored link can take a few minutes to work.
