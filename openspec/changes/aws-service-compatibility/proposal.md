# Proposal

## Why

Shortas has AWS code paths and Terraform, but today's services cannot run there. The click stream has no working AWS equivalent, the Redis client cannot speak the TLS that ElastiCache is configured to require, and several services have no AWS settings at all. This change makes the services themselves ready, so the infrastructure can be built on code that is known to work.

## What Changes

- Clicks and conversions can travel over Amazon Kinesis as well as Fluvio, chosen by configuration. AWS uses Kinesis; Hetzner and local stacks keep Fluvio.
- Each stream's reader keeps its position in DynamoDB on AWS, and only one reader of a stream is active at a time.
- Click Tracker connects to Redis over TLS.
- Every service has one `aws` settings profile with no environment names in it. Table names, streams and addresses come from the environment. The `aws-dev` profiles are removed. **BREAKING** (AWS configuration only; nothing runs on it).
- A service on AWS stops at startup with a clear error when a required setting is missing, instead of falling back to a local default.
- Route search is confirmed to work on Amazon OpenSearch, and search errors are no longer ignored.
- The unused ACME challenge stores and the DynamoDB `challenges` settings are removed. Challenges are already served as ordinary routes.

Not included: Terraform (`aws-two-vpc-infrastructure`), deployment and monitoring (`aws-deploy-and-operations`), and several active readers per stream. There is no production environment yet, so there is no data to move.

## Capabilities

### New Capabilities

- `aws-service-runtime`: how services run on AWS: managed stores, credentials from the task role, encrypted connections, and refusing to start when misconfigured.

### Modified Capabilities

- `click-recording`: the recording guarantees hold on either event stream, with one active reader per stream and recovery after a long store outage.

## Impact

- **`redirect/shortas-stream`**: record positions, stream selection, a Kinesis reader and producer, the position store.
- **`click-router`, `click-tracker`, `click-aggregator`, `conversion-attributor`**: stream settings and wiring.
- **`click-router-api`, `cert-bot`, `domain-verifier`, `route-verifier`, `route-icon-worker`, `click-aggregator-api`, `api`, `notification-worker`, `billing-sync`**: AWS profiles and startup checks.
- **`api`**: search client.
- **Dependencies**: `aws-sdk-kinesis` is used again; `redis` gains a TLS feature.
- **Prerequisite**: `trusted-click-ip` (branch `worktree-trusted-click-ip`) must be merged first. On AWS, visitors will reach Click Router directly, and without it they can choose their own recorded address with a header.
- **Overlap**: `batch-session-detection` also changes Click Tracker's Redis code. Whichever lands second is rebased.
