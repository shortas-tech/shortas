# AWS deployment

Terraform for running Shortas on AWS, in `us-east-1`. Services run on ECS Fargate, and self-hosted stores are replaced by managed ones where AWS has an equivalent.

| Elsewhere | AWS |
|---|---|
| MongoDB | DynamoDB |
| PostgreSQL | Aurora PostgreSQL (Serverless v2) |
| Redis | ElastiCache |
| RabbitMQ | Amazon MQ |
| Elasticsearch | OpenSearch |
| Fluvio | Kinesis |
| MinIO | S3 |
| Keycloak | Cognito |
| Dashboard, admin, landing and guide containers | S3 and CloudFront |
| ClickHouse | ClickHouse on EC2, with old data and backups in S3 |

## Networks

Each environment has two VPCs. Click Router, `pages` and the Management API are in the **front**. Everything else is in the **backend**, which has no public entry.

![Shortas on AWS: visitors and customers enter through load balancers and CloudFront, the front VPC reaches the backend VPC over seven PrivateLink ports, and clicks flow through Kinesis to ClickHouse](../../../docs/images/aws.svg)

The numbers follow a click: the redirect (1), its way through Kinesis to ClickHouse (2 to 4), and the statistics in the dashboard (5).

The front reaches the backend on seven ports, and the backend can't open connections to the front:

| Port | To | Open to |
|---|---|---|
| 5671 | Message broker | Click Router, Management API |
| 5432 | PostgreSQL | Management API |
| 443 | OpenSearch | Management API |
| 5810 | Click Router API | Management API |
| 5820 | Click Aggregator API | Management API |
| 5830 | Domain Verifier | Management API |
| 5831 | Route Verifier | Management API |

Every allowed connection is listed in [`modules/platform/connections.tf`](modules/platform/connections.tf). Security group rules are generated from it, so a new connection is one line there.

## Layout

| Directory | Contents |
|---|---|
| `bootstrap` | The bucket for Terraform's state and the domains' DNS zones. Once per AWS account. |
| `environments/<env>/platform` | Networks, stores, load balancers, sites, roles and secrets |
| `environments/<env>/services` | ECS services. Only a release changes these. |
| `modules/platform`, `modules/services` | What both environments share. The environments hold only values. |

`dev` has single instances and one NAT gateway per VPC, and runs workers on spare capacity. `prod` has replicas, one NAT gateway per zone and protection against deletion (`protected`).

## Create an environment

The steps are the same for `dev` and `prod`. What differs is listed under [Before `prod`](#before-prod).

You need:

- Terraform 1.11 or later (`terraform version`)
- the AWS CLI, signed in to the right account. Use an administrator who isn't the root user.
- a domain whose DNS you can change

Run everything below in one terminal, from `infra/aws/terraform`:

```bash
export AWS_PROFILE=shortas-dev      # your profile
export AWS_REGION=us-east-1
export ENVIRONMENT=dev              # or prod
aws sts get-caller-identity         # is this the right account?
```

### 1. State bucket and DNS zone

Once per account, and again whenever an environment's domain is added. List all domains in `bootstrap/terraform.tfvars`:

```hcl
domains = ["dev.example.com", "example.com"]
```

```bash
terraform -chdir=bootstrap init
terraform -chdir=bootstrap apply
terraform -chdir=bootstrap output          # name servers, zone IDs, bucket
export STATE_BUCKET=$(terraform -chdir=bootstrap output -raw state_bucket)
```

- If the account already has the OpenSearch service-linked role, add `-var create_opensearch_role=false`.
- If it already lets GitHub sign in, take that over first: `terraform -chdir=bootstrap import aws_iam_openid_connect_provider.github arn:aws:iam::<account>:oidc-provider/token.actions.githubusercontent.com`.
- `bootstrap/terraform.tfstate` is only on your machine. Keep a copy somewhere safe.

Enter the zone's four name servers as NS records at the provider that manages the parent domain. For a domain that isn't a subdomain, replace its name servers instead, after copying its existing records to the new zone. Continue when this lists them:

```bash
curl -s "https://dns.google/resolve?name=dev.example.com&type=NS"
```

### 2. Platform

Networks, databases, load balancers, sites, roles and secrets. **This starts the costs**, and takes about 40 minutes.

```bash
cd environments/$ENVIRONMENT/platform
cp -n terraform.tfvars.example terraform.tfvars     # fill in the domain and zone ID
terraform init -backend-config=bucket=$STATE_BUCKET
terraform plan -out=tfplan                          # read it before going on
terraform apply tfplan && rm tfplan
terraform output
cd -
```

Don't interrupt `apply`, and stay signed in while it runs. If it fails, fix the cause, then plan and apply again: it continues where it stopped.

### 3. Secrets from outside

Terraform generates all passwords itself. Only these values come from other providers, and it creates their secrets empty:

| Secret | Keys | Needed |
|---|---|---|
| `shortas/<env>/external/safe-browsing` | `GSB_API_KEY`: an API key for Google's Safe Browsing API | always |
| `shortas/<env>/external/polar` | `APP__BILLING__POLAR__ACCESS_TOKEN`, `APP__BILLING__POLAR__WEBHOOK_SECRET`, `APP__BILLING__POLAR__PRODUCTS__PRO` and `APP__BILLING__POLAR__PRODUCTS__AGENCY` (the products' IDs) | for paid plans |

Enter them in your terminal. A new terminal needs the variables again:

```bash
export ENVIRONMENT=dev AWS_REGION=us-east-1      # or prod; and AWS_PROFILE, if you use one
```

`read -rs` waits for you to paste a value and press Enter. It shows nothing and keeps the value out of the shell's history. Run each `read` line by itself: if you paste a whole block, it takes the next line as the value.

**Safe Browsing:**

```bash
read -rs KEY
printf '{"GSB_API_KEY":"%s"}' "$KEY" | aws secretsmanager put-secret-value \
  --secret-id shortas/$ENVIRONMENT/external/safe-browsing --secret-string file:///dev/stdin
unset KEY
```

**Polar**, always all four values together, because each call replaces the whole secret. All four names must be there, or the services don't start; an empty product ID means that the plan can't be bought:

```bash
read -rs TOKEN        # access token
read -rs WEBHOOK      # webhook secret
read -r PRO           # Pro product ID, which isn't secret
read -r AGENCY        # Agency product ID
printf '{"APP__BILLING__POLAR__ACCESS_TOKEN":"%s","APP__BILLING__POLAR__WEBHOOK_SECRET":"%s","APP__BILLING__POLAR__PRODUCTS__PRO":"%s","APP__BILLING__POLAR__PRODUCTS__AGENCY":"%s"}' \
  "$TOKEN" "$WEBHOOK" "$PRO" "$AGENCY" | aws secretsmanager put-secret-value \
  --secret-id shortas/$ENVIRONMENT/external/polar --secret-string file:///dev/stdin
unset TOKEN WEBHOOK PRO AGENCY
```

**Check** that the keys are there. This shows the length of each value, not the value (needs `jq`):

```bash
aws secretsmanager get-secret-value --secret-id shortas/$ENVIRONMENT/external/safe-browsing \
  --query SecretString --output text | jq 'map_values(length)'
```

An error that the secret can't be found means that no value was entered yet, or that `$ENVIRONMENT` or the region is wrong.

**To change a value later,** enter it again the same way. Services read secrets only when they start, so restart the ones that use it: `safe-browsing` for the Google key, `api` and `billing-sync` for Polar.

```bash
aws ecs update-service --cluster shortas-$ENVIRONMENT --service safe-browsing \
  --force-new-deployment --query service.serviceName
```

Don't change the other secrets under `shortas/<env>/` by hand: Terraform sets them, and would put its own values back.

### 4. First release

This prepares the databases and starts the services and sites. It is the same as every later one: see [Release](#release).

```bash
../scripts/release.sh $ENVIRONMENT origin/main
```

### 5. Link domains

Link domains below the environment's own domain, such as `go.dev.example.com`, are set up by Terraform. For any other, do this:

Point each link domain's A records at the `router_addresses` output of the platform. Customers' own domains use the same addresses. They stay the same until the environment is deleted.

Administrators are members of the Cognito group `admin`: see [Admin panel](../../../docs/operate/admin-panel.md#aws).

### 6. Alarms

Problems are reported to one SNS topic per environment. Addresses aren't in Terraform, because this repository is public, so subscribe each one by hand. Do it after the first release: until then, Click Router's addresses don't answer and the alarms say so.

```bash
export ALARMS=$(aws sns list-topics --output text \
  --query "Topics[?ends_with(TopicArn, ':shortas-$ENVIRONMENT-alarms')].TopicArn")
aws sns subscribe --topic-arn $ALARMS --protocol email --notification-endpoint <address>
aws sns list-subscriptions-by-topic --topic-arn $ALARMS --query 'Subscriptions[].[Endpoint,SubscriptionArn]' --output table
```

AWS sends a message with a link that must be opened first; until then the list shows `PendingConfirmation`. Then send a test message:

```bash
aws sns publish --topic-arn $ALARMS --subject "Test" --message "Alarms of $ENVIRONMENT arrive here."
```

To have a real link checked from outside, create one in the dashboard that nobody will delete, set `test_link = "https://<link domain>/<link>"` in the platform's `terraform.tfvars`, and apply the platform.

### Before `prod`

- **Elastic IPs:** `prod` needs 9 and `dev` uses 4, but an account starts with a limit of 5. Ask for more under Service Quotas → Amazon EC2.
- **Email:** ask AWS to take Amazon SES out of its sandbox. Until then it only sends to verified addresses.
- **Cost:** `prod` costs several times as much as `dev`. The estimate is in the change `aws-two-vpc-infrastructure`, task 6.4.
- **DNS:** `prod` starts without public names, so that it can be tested first. When it should go live, set `publish_dns = true` in its `terraform.tfvars`, and apply the platform and then release again. Sign-in then moves from Cognito's address to `auth.<domain>`, so everyone has to sign in again.
- **Paid plans:** fill in the `polar` secret, then set `billing_enabled = true` in the platform's `terraform.tfvars`, and apply the platform and then release again.

## Release

Nothing is released by itself: merging only validates the Terraform and builds images. A person starts every release, from GitHub or from a terminal. Both run [`release.sh`](../scripts/release.sh), which

1. checks that the commit's images are published
2. shows what changes in the services, and waits for a yes
3. copies the images to AWS, unchanged
4. prepares the databases: PostgreSQL users and ClickHouse migrations. **If this fails, it stops, and the services stay as they were.**
5. updates the services and waits until all of them are healthy. ECS puts back the previous version of a service that isn't, and the release fails.
6. publishes the notification templates and the three sites
7. checks the public addresses

Networks, databases and everything else in `platform` is never part of a release. Apply that yourself, before the release that needs it.

**From GitHub:** Actions → **Release to AWS** → **Run workflow**. Choose the environment, and a commit on `main` or nothing for the newest. `prod` shows the changes and then waits for an approval. If they are different by the time it is approved, it stops.

**From a terminal**, signed in to AWS, with Docker running:

```bash
git fetch
infra/aws/scripts/release.sh dev origin/main --plan      # only show the changes
infra/aws/scripts/release.sh dev origin/main
```

**To go back,** release the previous commit in the same way. Database changes stay: they only add things, so the previous version still works with them. If a pull request says that its migration removes or rewrites something, restore the backup instead.

**When a release fails,** it says which service, and why. The full output is in CloudWatch: `aws logs tail /shortas/<env>/<service>`. The repository is public, and so are its workflows' logs, so releases from GitHub don't show it.

### Releases from GitHub

Once per environment, after its platform exists:

1. **Two GitHub environments:** under Settings → Environments, create `dev` and `dev-plan` (or `prod` and `prod-plan`). In each, allow only the branch `main` under *Deployment branches*, and add the secret `AWS_ACCOUNT_ID`: the account's number, which keeps it out of public logs. There are no AWS keys.
2. **For `prod` only:** turn on *Required reviewers* in `prod`, not in `prod-plan`. The workflow refuses to run without them. If you are the only reviewer, leave *Prevent self-review* off.

GitHub proves to AWS which repository and environment a job runs for, and gets one of two roles ([`releases.tf`](modules/platform/releases.tf)). The one for `prod-plan` can only look. The other can change services, sites and images, but not the platform. It can run tasks as any service though, and so reach the data: **whoever can approve a release to `prod` can get at everything in it.**

If the repository is moved or renamed, change `github_subject` in `environments/<env>/platform/main.tf`.

## Delete an environment

> **This deletes all data of the environment: users, links, clicks and backups.** It can't be undone. Check `$ENVIRONMENT` and `aws sts get-caller-identity` first.

Stopping the services alone saves little: most of the cost is the platform.

1. **For `prod` only, turn off the protection.** Until then AWS refuses to delete the databases and load balancers, and Terraform refuses to delete buckets with files in them. `dev` isn't protected.

   ```bash
   terraform -chdir=environments/prod/platform apply -var protected=false
   ```

2. **Delete the services.** `image_tag` can be anything here.

   ```bash
   cd environments/$ENVIRONMENT/services
   terraform destroy -var state_bucket=$STATE_BUCKET -var image_tag=none
   cd -
   ```

3. **Release three things Terraform never deletes by itself:** Click Router's public addresses, ClickHouse's data volume and the key for domains' TXT values. This only makes Terraform forget them. Steps 5 and 6 delete the first two.

   ```bash
   cd environments/$ENVIRONMENT/platform
   terraform state rm 'module.platform.aws_eip.router' \
     'module.platform.module.clickhouse.aws_ebs_volume.data' \
     'module.platform.random_password.domain_txt'
   ```

4. **Delete the platform.** It takes about 30 minutes. If it is interrupted, run it again: it continues where it stopped. If Terraform then says that the state is locked, and nobody else is working on it, release the lock with `terraform force-unlock <ID>`. For `prod`, add `-var protected=false`.

   ```bash
   terraform destroy
   cd -
   ```

5. **Release the public addresses.** They cost money as long as they exist, and can't be got back.

   ```bash
   aws ec2 describe-addresses --filters "Name=tag:Name,Values=shortas-$ENVIRONMENT-router-*" \
     --query 'Addresses[].[AllocationId,PublicIp]' --output table
   aws ec2 release-address --allocation-id <AllocationId>      # for each one
   ```

6. **Delete ClickHouse's data volume.**

   ```bash
   aws ec2 describe-volumes --filters "Name=tag:Name,Values=shortas-$ENVIRONMENT-clickhouse" \
     --query 'Volumes[].[VolumeId,Size,State]' --output table
   aws ec2 delete-volume --volume-id <VolumeId>
   ```

7. **Remove the DNS records of link domains** that are managed elsewhere, such as customers' own domains. They point at addresses that someone else can now get, who could then serve their own content under those names.

8. **Check what is left.** This list can still show deleted things for some hours.

   ```bash
   aws resourcegroupstaggingapi get-resources \
     --tag-filters Key=Project,Values=shortas Key=Environment,Values=$ENVIRONMENT \
     --query 'ResourceTagMappingList[].ResourceARN' --output table
   ```

What stays on purpose:

- **`prod`'s last database snapshot**, `shortas-prod-final`. It costs a little until you delete it. A new `prod` can't be deleted again while a snapshot with this name exists.
- **`prod`'s secrets**, which AWS keeps for 30 days. Their names are taken until then, so `prod` can't be created again before that, unless you delete them with `aws secretsmanager delete-secret --force-delete-without-recovery`.
- **Log groups that AWS created itself**, such as the broker's. Find them with `aws logs describe-log-groups` and delete them with `aws logs delete-log-group --log-group-name <name>`.
- **`bootstrap`:** the state bucket and the DNS zones, for less than a dollar a month. Keep them if you might create an environment again: a new zone gets other name servers. To remove them for good, first delete the NS records at the parent domain, then delete both in the AWS console.

## Operate

**When an alarm goes off,** see the [runbook](../../../docs/operate/aws-runbook.md). The CloudWatch dashboard `shortas-<env>` shows everything on one page.

```bash
aws logs tail /shortas/dev/click-router --follow

# A shell in a task, in dev only
aws ecs execute-command --cluster shortas-dev --task <task> --container api --interactive --command /bin/sh
```

- **Secrets:** Terraform's state contains generated passwords. Only operators should be able to read the state bucket.
- **Settings:** [`docs/operate/aws-settings.md`](../../../docs/operate/aws-settings.md) lists every service's variables. A test compares them with `modules/services`.
- **Logs** are kept for 14 days in `dev` and 90 in `prod`: `log_retention_days` in `environments/<env>/platform/main.tf`.
- **Metrics:** each metric is billed, so services send only those listed in `modules/services/alarms.tf`, through a container named `metrics` beside them. Alarms are in the same file and in `modules/platform/monitoring.tf`. A new alarm needs an entry in the runbook: a test checks it.
- **Copied images:** `safe-browsing` and `cloudwatch-agent` are fixed versions of public images. To update one, change its version and tag in `release.sh`, and the tag in `environments/<env>/services/main.tf`.
- **Scaling:** in `prod`, Click Router, the Management API, Click Router API and Click Aggregator API add tasks when their average CPU use passes 60%, between the `count_min` and `count_max` in `environments/prod/services/main.tf`. The other services have a fixed number of tasks, and Click Tracker, Click Aggregator, Conversion Attributor and Cert Bot must never run more than one. PostgreSQL scales between its minimum and maximum size, and DynamoDB and `prod`'s Kinesis streams by themselves. Redis, the broker, OpenSearch and ClickHouse don't scale: change their size in `environments/<env>/platform/main.tf`. `dev` doesn't scale its services.
- **Firewall:** managed rules only count matches at first, because links can look like attacks. After reviewing the counts, set `waf_blocks = true`. The rate limit always blocks.
- **Protected resources:** Terraform refuses to delete Click Router's addresses, ClickHouse's data volume and the key for domains' TXT values. See [Delete an environment](#delete-an-environment).
- **Backups:** the runbook says [how to restore](../../../docs/operate/aws-runbook.md#restore-data) each of them.

  | Data | Backup | Kept |
  |---|---|---|
  | ClickHouse | every night at 03:15 UTC to S3: a full one on Sundays, only the changes on other days | 1 to 2 weeks |
  | PostgreSQL | continuous | 14 days in `prod`, 3 in `dev` |
  | DynamoDB, except the readers' positions | continuous | 35 days |
  | Cert Bot's Let's Encrypt account key | every day, by AWS Backup | 35 days |

## Maintain ClickHouse

ClickHouse runs on one EC2 instance. Its data is on a separate disk, so the instance can be replaced without losing anything. While ClickHouse is down, links keep redirecting, clicks wait in Kinesis for up to 7 days and are stored afterwards, and statistics don't load.

Set the variables from [Create an environment](#create-an-environment) first, then:

```bash
cd environments/$ENVIRONMENT/platform
export INSTANCE=$(terraform output -raw clickhouse_instance_id)
aws ssm start-session --target $INSTANCE       # a shell on the instance; needs the Session Manager plugin
```

**Before any of the changes below,** make a backup and look at its result. In the shell on the instance:

```bash
sudo /usr/local/bin/clickhouse-backup; sudo tail -3 /var/log/clickhouse-backup.log
```

The server runs the backup scripts of `redirect/click-aggregator-api/scripts`, and gets them when it is created. So a change to one of them replaces the instance the next time the platform is applied: a few minutes without ClickHouse, as below.

### Renew the instance

Do this to get the newest Amazon Linux image with its security updates, or when the instance is broken. It takes a few minutes.

```bash
terraform plan -replace='module.platform.module.clickhouse.aws_instance.this' -out=tfplan
terraform apply tfplan && rm tfplan
```

The plan must replace only the instance and its `aws_volume_attachment`. **Stop if it wants to delete or replace `aws_ebs_volume`:** that is the data.

The new instance installs ClickHouse, takes over the disk and gets the old name. Services reconnect by themselves. Check it with the new `clickhouse_instance_id`:

```bash
sudo systemctl is-active clickhouse-server
df -h /var/lib/clickhouse
sudo tail -5 /var/log/cloud-init-output.log     # if something is wrong
```

A click stored at the moment of the change can be stored twice.

### Update ClickHouse or change the instance size

- **Version:** change the default of `clickhouse_version` in `modules/clickhouse-server/main.tf`, then plan and apply. The instance is replaced as above. Read ClickHouse's release notes first, and try it in `dev`: data written by a newer version may not be readable by an older one, so going back can mean restoring the backup.
- **Size:** change `clickhouse_instance` in `environments/<env>/platform/main.tf`, then plan and apply. The instance is stopped and started again with the same data. It must be an Intel or AMD type (not `r7g`, for example), because the image is for x86.

### Make the disk larger

This needs no downtime. A disk can't be made smaller again.

1. Raise `clickhouse_volume_gb` in `environments/<env>/platform/main.tf`, then plan and apply. The plan must show `aws_ebs_volume` as **updated in-place**.
2. Wait until AWS reports `optimizing` or `completed`:

   ```bash
   aws ec2 describe-volumes-modifications --filters Name=modification-state,Values=modifying,optimizing,completed \
     --query 'VolumesModifications[].[VolumeId,ModificationState,TargetSize]' --output table
   ```

3. Let the file system use the new space, in the shell on the instance:

   ```bash
   sudo xfs_growfs /var/lib/clickhouse
   df -h /var/lib/clickhouse
   ```

AWS allows the next change to the same disk only after about 6 hours, so choose the size generously.

Clicks older than 30 days move to S3 by themselves, so the disk holds mostly the last month and the statistics tables.

## Check changes

```bash
terraform fmt -recursive
./check.sh validate
./check.sh test       # against a mocked AWS: needs no account
../scripts/tests/release_test.sh
```
