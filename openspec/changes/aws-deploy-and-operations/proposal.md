# Proposal

## Why

The AWS scripts build images by hand, update services without applying database migrations, and use tags that can change after release. Alarms cover the infrastructure but not lost clicks or stalled readers, and no restore has been tried on AWS. This change makes AWS releases repeatable and problems visible before customers depend on it.

## What Changes

- One release command, also available as a manually started GitHub workflow, deploys one commit to `dev` or `prod`: images, migrations, services, notification templates and the three sites.
- AWS uses the same images as Hetzner, copied from our existing registry by commit. Nothing is built separately for AWS.
- Migrations and database users are applied before new service versions start. A failed migration stops the release.
- Services' metrics go to CloudWatch, with a dashboard and alarms for lost clicks, stalled readers, failed certificates, database problems and overdue backups.
- ClickHouse and Postgres restores are tested, and written down as runbooks.
- A go-live checklist covers what must be settled before customers use AWS.
- The scripts `deploy-infra.sh`, `build-push-images.sh`, `deploy-services.sh` and `setup-secrets.sh` are replaced. `grant-admins.sh` stays.

Not included: automatic deployment on merge, blue/green releases, moving to Google Web Risk, and replacing Prometheus and Grafana on Hetzner.

## Capabilities

### New Capabilities

- `aws-operations`: how AWS environments are released, watched, backed up and restored.

### Modified Capabilities

None.

## Impact

- **`infra/aws`**: scripts, alarms, dashboard, metrics collection, backup rules.
- **`.github`**: a deploy workflow, and one new image for database setup in `images.json`.
- **`redirect/click-aggregator-api/scripts`**: backup and restore also work with a role instead of access keys.
- **Docs**: deployment, admin panel and AWS runbooks.
- **Depends on**: `aws-service-compatibility` and `aws-two-vpc-infrastructure`.
- **GitHub**: needs an AWS role that the workflow can use without stored keys.
