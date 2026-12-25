# Spec Delta

## Purpose

Makes AWS environments safe to run: releases can be repeated and undone, problems are reported before customers notice them, and data can be restored.

## ADDED Requirements

### Requirement: Releases deploy one commit
A release SHALL deploy the images, sites and notification templates of one commit to one environment. Releasing the same commit again SHALL change nothing that customers can see.

#### Scenario: Release to dev
- **WHEN** an operator releases a published commit to `dev`
- **THEN** every service and site runs that commit's version, and the release reports it

#### Scenario: Commit without images
- **WHEN** the commit has no published images
- **THEN** the release stops before changing anything

### Requirement: Database changes come first
A release SHALL apply database changes before it starts new service versions. If one fails, the release SHALL stop with the previous versions still running.

#### Scenario: Analytics migration fails
- **WHEN** an analytics migration fails
- **THEN** no service is updated, and the release reports the failed migration

### Requirement: Failed releases are undone
When a new service version does not become healthy, the service SHALL return to its previous version and the release SHALL be reported as failed.

#### Scenario: Service does not start
- **WHEN** a new version of the Management API fails its health check
- **THEN** the previous version keeps serving and the release fails

### Requirement: Return to an earlier version
An operator SHALL be able to release an earlier commit in the same way. The runbook SHALL say which database changes prevent this.

#### Scenario: Roll back
- **WHEN** the previous commit is released
- **THEN** services and sites run that commit's version

### Requirement: Production needs approval
A release or an infrastructure change to `prod` SHALL need a person's approval after the planned changes are shown. Releases from GitHub SHALL NOT use stored AWS keys. GitHub SHALL NOT apply Terraform or release to AWS unless a person starts it.

#### Scenario: Unapproved release
- **WHEN** a release to `prod` is started and not approved
- **THEN** nothing in `prod` changes

#### Scenario: Terraform change is merged
- **WHEN** a Terraform change is merged into `main`
- **THEN** GitHub only validates it, and nothing on AWS changes

### Requirement: Problems raise alarms
Operators SHALL be notified within ten minutes when clicks are dropped, a stream reader falls behind or stops, a public address fails, a service cannot keep running, or a data store nears its limits.

#### Scenario: Reader stops
- **WHEN** no tracker has read the click stream for five minutes while clicks arrive
- **THEN** operators are notified

#### Scenario: Clicks dropped
- **WHEN** Click Router drops clicks because its queue is full
- **THEN** operators are notified

#### Scenario: Problem ends
- **WHEN** the condition is over
- **THEN** the alarm returns to normal without anyone resetting it

### Requirement: Peaks lose no clicks
`prod` SHALL handle 2,000 clicks per second on average and scale to 40,000 without operator action. Click Router SHALL answer and no click SHALL be dropped while capacity is added.

#### Scenario: Sudden peak
- **WHEN** clicks rise from 2,000 to 40,000 per second
- **THEN** visitors are still redirected and every click is stored

#### Scenario: Peak ends
- **WHEN** clicks return to the average
- **THEN** the added capacity is removed without breaking open connections

### Requirement: Logs are kept centrally
Logs of every service SHALL be searchable in CloudWatch for a set period, 14 days in `dev` and 90 days in `prod`. They SHALL NOT contain secret values.

#### Scenario: Stopped task
- **WHEN** a task has stopped
- **THEN** its logs can still be searched

### Requirement: Data is backed up
Postgres, analytics and the DynamoDB tables that hold customer data SHALL be backed up at least daily. A missing or failed backup SHALL notify operators within a day.

#### Scenario: Analytics backup fails
- **WHEN** the nightly analytics backup fails or does not run
- **THEN** operators are notified within a day

### Requirement: Backups can be restored
A restore from each kind of backup SHALL be tested before `prod` serves customers, and every retained backup SHALL be restorable without first retrieving files from archive storage.

#### Scenario: Analytics restored
- **WHEN** the newest analytics backup is restored beside the live database
- **THEN** its row counts match those at the time of the backup

#### Scenario: Oldest backup
- **WHEN** the oldest retained analytics backup is restored
- **THEN** the restore starts at once
