# Proposal

## Why

The current AWS Terraform puts everything in one VPC where every service can reach every other on any port, and it cannot serve customers' own domains because the load balancer ends TLS with its own certificate. It also misses services added since it was written. This change replaces it with a public front network and a private backend network, joined only where a service needs it.

## What Changes

- **BREAKING** (AWS only): the single VPC is replaced by a front VPC and a backend VPC per environment.
  - Front: Click Router, the `pages` service and the Management API.
  - Backend: all other services and data stores, with no public entry.
- Front services reach the backend through AWS PrivateLink on seven ports, each open only to the services that need it. The backend cannot open connections to the front.
- Click Router gets fixed public addresses and handles TLS itself, so custom domains work. The Management API sits behind a separate load balancer with a web application firewall.
- The dashboard, admin panel and landing page move from containers to S3 and CloudFront.
- Kinesis replaces Fluvio. ClickHouse stays on our own EC2 instance, with old data and backups in S3.
- `conversion-attributor`, `billing-sync` and the link-safety lookup service are added.
- Every service gets its own role, security group and secrets.
- Route images are served through CloudFront from a private bucket. Notification templates get a private bucket of their own; today they would sit in the public images bucket.
- The `budget` environment, the unused root Terraform files, and the Keycloak and Fluvio resources are removed. `dev` and `prod` remain, in `us-east-1`.

Not included: publishing images and sites, running migrations, alarms and restore tests (`aws-deploy-and-operations`); a ClickHouse cluster; several regions; MCP on AWS. There is no production environment yet, so there is no data to move.

## Capabilities

### New Capabilities

- `aws-network-isolation`: what is reachable from the internet, what the front may reach in the backend, and which service may use each connection.
- `aws-hosting`: how the environment hosts services, sites, data and secrets on AWS.

### Modified Capabilities

- `custom-domain-tls`: custom domains work on AWS the same way as elsewhere.

## Impact

- **`infra/aws/terraform`**: rewritten. Modules for DynamoDB, Aurora, ElastiCache, Amazon MQ, OpenSearch, Cognito, ClickHouse and ECR are kept and adapted.
- **Docs**: `docs/deployment/index.md`, `docs/deployment/admin-panel.md`, `docs/architecture/index.md`, `infra/aws/terraform/README.md`.
- **Depends on**: `aws-service-compatibility`.
- **External services**: Google (link safety), Let's Encrypt and Polar, all outside AWS as today.
- **Cost**: two VPCs mean more NAT gateways and endpoints than one. An estimate is produced before `prod` is created.
