# Tasks

## 1. Prerequisites

- [x] 1.1 Confirm `trusted-click-ip` is merged to `main` and rebase on it. Verify that a request to Click Router with a forged `X-Forwarded-For` and no trusted proxies is recorded with the connection's address.
- [x] 1.2 Add an optional Compose file with DynamoDB Local, a Kinesis emulator, OpenSearch and a TLS-enabled Redis, and document it in `docs/development/index.md`. Verify by starting it from a clean checkout with the documented command.

## 2. Stream crate

- [x] 2.1 Change record positions to text, move skipped-record detection into `FluvioSource`, and reduce `Source` to `next` and `commit`. Verify that the existing reader tests pass and that a Fluvio backlog of several megabytes is read without a gap.
- [x] 2.2 Add stream selection to the settings, with Fluvio as the default. Verify with settings tests that unchanged Hetzner and local configuration still selects Fluvio.
- [x] 2.3 Add the DynamoDB lease and position store. Verify with DynamoDB Local tests for taking, renewing, releasing and expiring a lease, and for refusing a commit from a former owner.
- [x] 2.4 Add the Kinesis reader for several shards. Verify with emulator tests for resuming, an expired iterator, a split and a merge, and stopping during a batch.
- [x] 2.5 Add the Kinesis producer with its three sending behaviors. Verify with tests for a full batch, a partly refused batch, a lost answer and a full queue.
- [x] 2.6 Export reader lag and lease ownership as metrics. Verify that lag grows while a handler is blocked and returns to zero afterwards.

## 3. Click and conversion services

- [ ] 3.1 Publish clicks and conversions from Click Router through the selected stream, with the partition keys in the design. Verify that redirects stay fast with the emulator stopped, and that `clicks_dropped_total` counts the overflow.
- [ ] 3.2 Read and publish through the selected stream in Click Tracker, and enable Redis TLS. Verify session detection against the TLS Redis, and that an untrusted certificate fails with a clear error.
- [ ] 3.3 Read from the selected stream in Click Aggregator and Conversion Attributor. Verify that a click and its conversion reach ClickHouse over Kinesis.
- [ ] 3.4 Update the click delivery section of `docs/architecture/index.md`. Verify that its metric names match the running services.

## 4. AWS settings

- [ ] 4.1 Write one environment-neutral `aws.toml` for all 13 backend services, delete the `aws-dev.toml` files, and make the MongoDB and Fluvio sections optional. Verify that no AWS profile contains an environment name, and that every service loads it with only its documented variables set.
- [ ] 4.2 Check required settings at startup in AWS modes. Verify with a test per service that leaving out each required setting stops it with an error naming that setting.
- [ ] 4.3 List every service's AWS environment variables in `docs/deployment/aws-settings.md`, including Cert Bot's `CERTBOT__` prefix and the empty `LOKI_URL` that turns Loki off. Verify by starting each service from the list alone.

## 5. DynamoDB and search

- [ ] 5.1 Remove the unused challenge stores, traits, caches and table settings from Click Router and Click Router API. Verify that both build, and that on DynamoDB Local a stored challenge is answered by the router and is gone after deletion.
- [ ] 5.2 Run the DynamoDB tests that are currently ignored in both router services and the three workers, and fix what fails. Verify that they pass against DynamoDB Local.
- [ ] 5.3 Test route search against OpenSearch, apply the fallback in the design if needed, and log refused requests. Verify indexing, searching and deleting on OpenSearch and on the Elasticsearch version Hetzner uses.

## 6. Whole path

- [ ] 6.1 Run all services in the `aws` profile against the emulators. Verify a link, a conditional link, a certificate challenge, a click and a conversion from end to end, with no MongoDB or Fluvio running.
- [ ] 6.2 Send 50,000 clicks while killing and restarting the tracker and aggregator, then with ClickHouse stopped for ten minutes. Verify that every click is stored, and that duplicates are limited to the batches in progress when a process was killed.
- [ ] 6.3 Run `make test`, `make clippy` and the local Fluvio stack. Verify that there are no new failures and that clicks still arrive over Fluvio.
