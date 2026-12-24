# Design

## Context

`infra/aws/terraform` has three environments that repeat about 600 lines each, one VPC, one security group for all ECS services and one task role for all of them. All three pass `terraform validate`; the state settings are commented out, so nothing in the repository shows that they were ever applied.

The four internal APIs have no authentication. Network rules are their only protection.

## Goals / Non-Goals

**Goals:**
- The set of open connections can be read in one place in the code.
- An environment is described by a short list of values, so `dev` and `prod` cannot drift apart.

**Non-Goals:**
- High availability for ClickHouse.
- Authentication for the internal APIs.
- The lowest possible cost.

## Layout

```
                         Internet
     |                      |                       |
 CloudFront            NLB, fixed IPs          ALB + WAF
 S3 sites, images      TCP 80 / 443            HTTPS 443
                            |                       |
 +--------------------------|--- FRONT VPC ---------|-----------+
 |                          v                       v           |
 |  pages <------------ Click Router         Management API     |
 |                          |                       |           |
 +--------------------------|-----------------------|-----------+
                            | 5671                  | 7 ports
                            v      PrivateLink      v
 +---------------------- BACKEND VPC ---------------------------+
 | Amazon MQ   Aurora   OpenSearch   Redis   ClickHouse (EC2)   |
 | Click Router API      Click Aggregator API   Click Tracker   |
 | Click Aggregator      Conversion Attributor  Cert Bot        |
 | Domain Verifier       Route Verifier         Safe Browsing   |
 | Route Icon Worker     Notification Worker    Billing Sync    |
 +--------------------------------------------------------------+
   DynamoDB, Kinesis, S3, Secrets Manager, ECR, CloudWatch Logs:
   reached from each VPC through VPC endpoints
```

## Decisions

### 1. PrivateLink, not peering or a transit gateway

PrivateLink connections start only in the front and reach only what is published. Peering joins whole networks and leaves every limit to route tables and security groups.

| Target | How it is published | Port |
|---|---|---|
| Internal APIs | One internal NLB with four listeners, one endpoint service | 5810, 5820, 5830, 5831 |
| Aurora | Resource endpoint for the cluster's writer name | 5432 |
| Amazon MQ | Resource endpoint for the broker's name | 5671 |
| OpenSearch | Resource endpoint for the domain's name | 443 |

Resource endpoints avoid load balancers whose targets would have to follow the databases' changing addresses. Task 1.2 tried all three on AWS and each works, with its original name and certificate, so no fallback is needed. The database is linked by name and not by ARN: with an ARN, AWS also publishes the read-only endpoint and lists it first.

Clients must keep using each store's original name, or its certificate will not match. The front VPC gets private DNS records for exactly those names, pointing to the endpoints.

### 2. Rules sit on the endpoints

Each endpoint has its own security group. The broker's allows Click Router and the Management API; the others allow only the Management API. In the backend, each target accepts traffic only from the resource gateway, the internal NLB, or the named backend services that use it. No rule refers to a whole VPC range. The full list is one Terraform map, from which the rules are generated.

### 3. Two public load balancers

- **NLB for Click Router.** It passes TCP through, so the router presents each domain's certificate and answers ACME challenges on port 80. It has one Elastic IP per zone, client address preservation and cross-zone balancing. The addresses are given to Domain Verifier as `APP__DNS__ALLOWED_IPV4` and protected from deletion. The health check uses the router's metrics server (9092, `/health`), because port 5800 treats every path as a link.
- **ALB for the Management API.** It forwards every path on the API host, including Polar webhooks, and carries AWS WAF with managed rules and a rate limit. Its health check is `/health/live`, because `/health` fails while search or storage is down. Managed rules start in count mode, because routes contain arbitrary URLs that managed rules can mistake for attacks.

Click Router's trusted proxy list stays empty: clients reach it directly.

### 4. Internet access

Backend and API subnets use NAT. Click Router and `pages` have no route out: they need only AWS services and each other. Click Router loads QR images from S3 through the front's S3 endpoint, and the bucket policy allows reads from that endpoint. Domain Verifier queries public DNS servers directly, so its rules allow port 53 out.

`dev` has one NAT gateway per VPC, and endpoints in one zone; `prod` has both in every zone.

### 5. Sites on CloudFront

One module, used three times, creates a private bucket, a distribution with origin access control, a certificate and a headers policy matching that site's `nginx.conf`. A CloudFront Function sends paths without a file extension to `/index.html`, so deep links work and missing files still return 404. Terraform writes `env.js` from its own outputs, uncached. Site files are uploaded by `aws-deploy-and-operations`.

A fourth distribution serves route images.

### 6. ECS services

One module per service creates the task, role, security group, log group and secrets access. Fargate runs everything.

- Click Tracker, Click Aggregator, Conversion Attributor and Cert Bot run one task, and stop the old one before starting the new one. The Kinesis lease also protects the first three.
- `dev` uses Spot for backend workers only.
- Cert Bot keeps its Let's Encrypt account key on a small encrypted EFS volume, so restarts do not create new accounts.
- The link-safety container keeps its lists on task storage and downloads them again after a restart. Route Verifier already holds checks while lists are not ready. EFS is unsuitable for its SQLite file.

### 7. ClickHouse on EC2

One instance in one zone, on a separate encrypted data volume that Terraform will not delete. It gets a pinned image, automatic recovery, access through Session Manager instead of SSH, and its password from Secrets Manager at boot. The `cold` volume becomes an S3 disk. Backups read cold data too, so a restore does not depend on that bucket. ClickHouse 26.8 refuses to use the server's role in queries, so the backup allows it for its own session.

### 8. Database users

The Management API, Notification Worker and Billing Sync each get a secret for their own Postgres user. The API's user owns the schema, because the API applies its migrations at startup. Terraform does not run SQL, so `aws-deploy-and-operations` creates the users. It does so through the Data API, because nothing outside the network can connect. That needs access to the administrator's secret, which no service has.

### 9. Kinesis and DynamoDB

Three streams: raw clicks, enriched clicks, conversions, with seven days of retention. `prod` uses on-demand capacity; `dev` uses one shard each. DynamoDB gains `stream-positions` and loses `challenges`.

### 10. Two Terraform roots per environment

- `platform`: networks, data stores, load balancers, sites, roles, secrets.
- `services`: ECS services and task definitions, with the image tag as input.

Roles, security groups, log groups and secrets are in `platform`, because rules and access policies refer to them; decision 6's module takes them as input. A release then touches only `services` and cannot change a database. Both call shared modules with an environment's values. State is in S3 with its native locking, which needs Terraform 1.11 or later, in a bucket created by a small `bootstrap` root.

## Risks / Trade-offs

- [The Management API faces the internet and holds database credentials] → WAF, its own database user, and a role limited to its own data. This was accepted when placing it in the front.
- [Click Router can read the private keys of custom domains] → Read-only access to only the tables it serves from.
- [Resource endpoints may not work for a store] → Tried first, with a fallback.
- [WAF blocks valid requests] → Count mode first; blocking is switched on after reviewing `dev` traffic.
- [ClickHouse is a single server] → Clicks wait in Kinesis for up to seven days. Analytics are unavailable meanwhile.
- [More endpoints and NAT gateways cost more] → Estimate before `prod`; `dev` uses single instances and one zone where AWS allows it.
- [Deleting old Terraform that someone has applied] → Task 1.1 checks AWS and asks before anything is removed.

## Migration Plan

1. Create `dev` from empty and pass the connection tests.
2. Create `prod` the same way, without public DNS.
3. Point DNS at `prod` in `aws-deploy-and-operations`.

Nothing is live on AWS, so rollback is destroying the new environment. Hetzner is not touched.
