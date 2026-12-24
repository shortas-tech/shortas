# Tasks

## 1. Before building

- [x] 1.1 Check the AWS account and any state files for resources created by the old Terraform, using read-only commands. Verify that the result is noted here, and that the maintainer approves before anything found is changed or removed.
  - 2026-12-24: no Terraform state or plan files in the repository, its history, or `~/dev`. In the AWS account, every enabled region was listed with read-only commands: nothing of Shortas exists, and `us-east-1` is empty. `eu-central-1` has a separate quiz bot and an ECS cluster made in the console, which must be left alone. The maintainer approved removing the old Terraform files; removed the same day.
  - Found on the way: the account has no Route 53 hosted zone, email sending (SES) is still in the sandbox, and the limit of 5 Elastic IPs in `us-east-1` is enough for `dev` (4) but not for `prod` (9 more).
- [x] 1.2 In a temporary setup, connect from one VPC to Aurora, Amazon MQ and OpenSearch in another through resource endpoints, using their original names over TLS. Verify that a client connects to each and record which need the fallback. Destroy the setup afterwards.
  - 2026-12-24, in `us-east-1`: Aurora 15, RabbitMQ 3.13 and OpenSearch 2.19 were all reached from another VPC by their original names, with certificates that matched. The database and broker answered their own protocols, and OpenSearch stored and found a document. No fallback is needed. The backend's own addresses and other ports were unreachable.
  - Linked by ARN, the database gets two names, and the first is read-only. It is linked by its writer's name instead.
  - Amazon MQ no longer offers `mq.t3.micro` for RabbitMQ, so `dev` uses `mq.m7g.medium`, the smallest.
- [x] 1.3 Add the `bootstrap` root for the state bucket, and pin a provider version that supports resource endpoints. Verify that state is stored and locked by running two plans at once.
  - 2026-12-24: state is in the bucket. Of two plans started together, the second was refused because the first held the lock.

## 2. Networks

- [x] 2.1 Write the VPC module with subnets, NAT and AWS service endpoints, and use it for front and backend. Verify with `terraform validate` and a plan that the backend has no public subnets other than those for NAT.
- [x] 2.2 Write the connection map and generate security group rules from it. Verify with a Terraform test that it holds exactly the seven front-to-backend ports, that no rule allows a whole VPC range, and that no inbound rule in the backend allows `0.0.0.0/0`.
- [x] 2.3 Add the internal NLB, the endpoint service, the resource endpoints and the private DNS names. Verify from a test task in the front that each name resolves to an endpoint.
  - 2026-12-24, in `dev`: from the front, each name reached its store or API through its endpoint.

## 3. Data stores

- [x] 3.1 Adapt Aurora, ElastiCache, Amazon MQ and OpenSearch to the backend VPC, with encryption and per-service secrets. Verify with a plan that none is public.
- [x] 3.2 Update DynamoDB for the current tables and add the three Kinesis streams. Verify that every table and stream in `docs/deployment/aws-settings.md` exists in the plan.
- [x] 3.3 Split buckets into images, templates, ClickHouse cold data, ClickHouse backups and logs, all private. Verify that an anonymous request to each is denied, and that Click Router can read a QR image.
  - 2026-12-24, in `dev`: anonymous requests to all buckets are refused. Click Router served an uploaded QR code from the private bucket.
- [x] 3.4 Adapt the ClickHouse module as described in the design. Verify that data is still there after the instance is replaced, that rows moved to the cold volume can be queried, and that the startup script holds no password.
  - 2026-12-24: the start script was run on Amazon Linux 2023 against a local S3. Data survived a replacement, cold rows were queryable, the script held no password, and a restore worked with the cold bucket emptied. In `dev`, the instance was replaced: all rows were still there, clicks from the meantime arrived (one was stored twice, which a broken-off insert may cause), rows moved to S3 were queried, a backup ran, and the start script did not contain the password.

## 4. Services

- [x] 4.1 Write the ECS service module with its own role, security group, logs and secrets. Verify with a Terraform test that two services share none of them.
- [ ] 4.2 Define the 13 backend services, `pages` and the link-safety service in the `services` root, using the documented settings. For the checks in `dev`, push images, create the database users and apply the ClickHouse migrations by hand; `aws-deploy-and-operations` automates this. Verify in `dev` that all reach a healthy state and that health checks use the paths and ports each service really serves.
  - 2026-12-24, in `dev`: all 14 services run and are healthy. Billing Sync is still to check: it runs only with paid plans turned on.
- [x] 4.3 Give each role only the access its service uses. Verify in `dev` that Click Router's role cannot write certificates and the icon worker's role cannot read the database secret.
  - 2026-12-24, in `dev`: Click Router may read certificates and not write them, and neither role of the icon worker may read the database password.
- [x] 4.4 Add the EFS volume for Cert Bot's account key. Verify that a restarted Cert Bot uses the same Let's Encrypt account.
  - 2026-12-24, in `dev`: the first start created an account, and the next task loaded it from the volume.

## 5. Public entry

- [x] 5.1 Add the NLB with fixed addresses for Click Router. Verify that a request over HTTP and HTTPS is recorded with the caller's real address, and that the addresses survive a change to the load balancer's targets.
  - 2026-12-24, in `dev`: HTTP and HTTPS clicks were recorded with the caller's real address, and a forged `X-Forwarded-For` was ignored. After Click Router's tasks were replaced the addresses were the same, and 100 of 100 requests meanwhile were redirected.
- [ ] 5.2 Add the ALB, its certificate and WAF in count mode for the Management API. Verify that `/health`, `/api/*` and the Polar webhook path reach the API, and that port 80 redirects.
  - 2026-12-24, in `dev`: `/health` and `/api/*` answer, port 80 redirects, and managed rules count. The webhook path reaches the API's host rule, but paid plans are off, so the API answers 404. Check it again with paid plans on.
- [x] 5.3 Add the site module, three sites and the images distribution. Verify with a sample file set the headers of each site against its `nginx.conf`, a deep link, a missing file, and `env.js` caching.
  - 2026-12-24, in `dev`: headers of the start page, a built file, an icon and `env.js` match each site's `nginx.conf`. A deep link loads the app, a missing file is a 404, and `env.js` is not cached. The images address served an image.
- [ ] 5.4 Update the Cognito module for the CloudFront addresses. Verify signing in to and out of the dashboard and the admin panel in `dev`.
  - 2026-12-24, in `dev`: signing in to the dashboard and signing out of both apps work, and the admin API refuses a user outside the group. Signing in to the admin panel as an administrator is still to check.

## 6. Environments

- [x] 6.1 Build the `platform` and `services` roots for `dev` and `prod` from shared modules. Remove `budget`, the old root files, and the Keycloak and Fluvio resources, once 1.1 is approved. Verify that a second plan in `dev` is empty.
  - 2026-12-24, in `dev`: second plans of both roots are empty. The old Terraform is removed.
- [x] 6.2 Add Terraform formatting, validation and tests to CI. Verify that a pull request with a badly formatted file fails.
  - 2026-12-24: pull request 47 had one badly formatted file, and its check failed at the formatting step. Pull request 46 is formatted correctly and passed.
- [ ] 6.3 Rewrite the AWS README and the AWS parts of the deployment, admin panel and architecture docs, with the connection table. Verify by following them in `dev`.
  - 2026-12-24: `dev` was created and deleted again by the runbook's steps, and the runbook corrected where they differed. The steps for `prod` are untried. `dev` no longer exists, so the open checks below need a new one.
- [ ] 6.4 Estimate the monthly cost of `dev` and `prod`. Verify that the maintainer has approved it here before `prod` is created.
  - Estimate of 2026-12-24, in US dollars a month with little traffic, before tax. From AWS's public price lists for `us-east-1`, except NAT gateways, EC2 and disks, which are from memory. Data transfer comes on top.

    | | dev | prod |
    |---|---|---|
    | Message broker | 100 | 600 (three nodes) |
    | ECS tasks | 85 | 425 |
    | Redis | 12 | 320 |
    | NAT gateways | 65 | 195 |
    | AWS service endpoints and PrivateLink | 115 | 305 |
    | OpenSearch | 27 | 270 |
    | ClickHouse | 105 | 235 |
    | Aurora, at its smallest size | 45 | 180 |
    | Kinesis | 75 | 100 |
    | Load balancers, public addresses, firewall | 85 | 110 |
    | Logs, secrets, S3 | 20 | 80 |
    | **Total** | **about 730** | **about 2,800** |

## 7. Whole environment

- [x] 7.1 From tasks in each front service and in one worker, try every backend port and the reverse direction. Verify that only the connections in the spec succeed.
  - 2026-12-24, in `dev`: tried from Click Router, `pages`, the Management API and a worker. Only the connections in the spec succeeded.
- [x] 7.2 Scan the public addresses of `dev`. Verify that only 80 and 443 answer and that the metrics port does not.
  - 2026-12-24, in `dev`: 28 common ports tried on all four public addresses: only 80 and 443 answer.
- [ ] 7.3 Add a custom domain in `dev` with Let's Encrypt's staging directory. Verify that it is issued and served, and that a click and a conversion on it appear in the dashboard.
  - 2026-12-24, in `dev`: a shared link domain got its certificate from the staging service, and a click and a conversion on it were stored and attributed. A customer's own domain is still to check.
