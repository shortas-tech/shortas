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
| Dashboard, admin and landing containers | S3 and CloudFront |
| ClickHouse | ClickHouse on EC2, with old data and backups in S3 |

> The scripts in `infra/aws/scripts`, except `grant-admins.sh`, are for a previous setup and don't work with this one.

## Networks

Each environment has two VPCs. Click Router, `pages` and the Management API are in the **front**. Everything else is in the **backend**, which has no public entry.

```
                         Internet
     |                      |                       |
 CloudFront            NLB, fixed IPs          ALB + WAF
 S3 sites, images      TCP 80 / 443            HTTPS 443
                            |                       |
 +--------------------------|--- FRONT VPC ---------|-----------+
 |  pages <------------ Click Router         Management API     |
 +--------------------------|-----------------------|-----------+
                            | 5671   PrivateLink    | 7 ports
 +--------------------------v--- BACKEND VPC -------v-----------+
 |  data stores, internal APIs, workers                         |
 +--------------------------------------------------------------+
```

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
| `environments/<env>/services` | ECS services. A release changes only these. |
| `modules/platform`, `modules/services` | What both environments share. The environments hold only values. |

`dev` has single instances and one NAT gateway per VPC, and runs workers on spare capacity. `prod` has replicas, one NAT gateway per zone and protection against deletion.

## Create an environment

You need Terraform 1.11 or later, the AWS CLI with credentials, and a domain whose DNS you can change.

1. Create the state bucket and the DNS zones, once per account. List the environments' domains in `bootstrap/terraform.tfvars`. Keep `bootstrap/terraform.tfstate` somewhere safe.

   ```bash
   cd bootstrap && terraform init && terraform apply
   ```

   If the account already has the OpenSearch service-linked role, add `-var create_opensearch_role=false`.

   Then enter each zone's name servers, from the `zones` output, as NS records at the provider that manages the parent domain. The next step waits for this: AWS issues no certificate before the domain resolves.

2. Create the platform. It takes about 40 minutes.

   ```bash
   cd environments/dev/platform
   cp terraform.tfvars.example terraform.tfvars    # fill in
   terraform init -backend-config=bucket=<state bucket>
   terraform apply
   ```

3. Fill in the secrets that come from outside, as JSON:

   | Secret | Keys |
   |---|---|
   | `shortas/<env>/external/safe-browsing` | `GSB_API_KEY` |
   | `shortas/<env>/external/polar`, for paid plans only | `APP__BILLING__POLAR__ACCESS_TOKEN`, `APP__BILLING__POLAR__WEBHOOK_SECRET`, `APP__BILLING__POLAR__PRODUCTS__PRO` |

4. Prepare what Terraform can't reach:
   - Push the images to the `shortas/<env>/<service>` repositories. `safe-browsing` is a copy of `mlsecproject/gglsbl-rest`, tagged `1`.
   - Create the PostgreSQL users `shortas_api` (owner of the database `shortas`), `shortas_notifications` and `shortas_billing`. Their passwords are in the services' secrets, and the administrator's is in the `database_admin_secret_arn` output. Connect from a one-off task in the Management API's security group and private subnets.
   - Apply `redirect/click-aggregator-api/migrations` on the ClickHouse instance (`aws ssm start-session --target <clickhouse_instance_id>`).
   - Upload the built sites to the `site_buckets`, without `env.js`, which Terraform writes. Upload `workers/notification-templates/` to the `templates_bucket`.

5. Create the services:

   ```bash
   cd environments/dev/services
   terraform init -backend-config=bucket=<state bucket>
   terraform apply -var state_bucket=<state bucket> -var image_tag=<tag>
   ```

6. Point each link domain's A records at the `router_addresses`. Customers' own domains use the same addresses. They never change.

Administrators are members of the Cognito group `admin`: see [Admin panel](../../../docs/deployment/admin-panel.md#aws).

## Operate

```bash
aws logs tail /shortas/dev/click-router --follow

# A shell in a task, in dev only
aws ecs execute-command --cluster shortas-dev --task <task> --container api --interactive --command /bin/sh
```

- **Secrets:** Terraform's state contains generated passwords. Only operators should be able to read the state bucket.
- **Settings:** [`docs/deployment/aws-settings.md`](../../../docs/deployment/aws-settings.md) lists every service's variables. A test compares them with `modules/services`.
- **Firewall:** managed rules only count matches at first, because links can look like attacks. After reviewing the counts, set `waf_blocks = true`. The rate limit always blocks.
- **Protected resources:** Terraform refuses to delete Click Router's addresses, ClickHouse's data volume and the key for domains' TXT values. To remove an environment, first take them out of the state with `terraform state rm`.
- **ClickHouse backups** run every night at 03:15 UTC. To restore a table:

  ```bash
  clickhouse-client --password --s3_allow_server_credentials_in_user_queries 1 --query "
    RESTORE TABLE shortas.click_stream AS shortas.restored
    FROM S3('https://<backup bucket>.s3.us-east-1.amazonaws.com/clickhouse/<week>/<backup>')
    SETTINGS allow_different_table_def = 1"
  ```

## Check changes

```bash
terraform fmt -recursive
./check.sh validate
./check.sh test       # against a mocked AWS: needs no account
```
