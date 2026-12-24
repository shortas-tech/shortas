# Spec Delta

## Purpose

Describes how an AWS environment hosts Shortas: complete, defined in code, with managed services where AWS has one, and with each service limited to the data it needs.

## ADDED Requirements

### Requirement: Environments are defined in Terraform
Every AWS resource of an environment SHALL be created by Terraform from the repository, except the bucket that holds Terraform's own state and the values of external secrets. Applying unchanged code to an environment SHALL plan no changes.

#### Scenario: New environment
- **WHEN** an operator follows the runbook in an empty AWS account
- **THEN** a working environment is created without changes made in the AWS console

#### Scenario: Nothing changed
- **WHEN** the same code is planned right after it was applied
- **THEN** the plan is empty

### Requirement: Every service is present
An AWS environment SHALL run every service that the Hetzner environment runs, except those replaced by an AWS service.

#### Scenario: Conversions and billing
- **WHEN** an environment is running
- **THEN** conversions are attributed and subscriptions are synchronized

### Requirement: Least access to data
Each service SHALL run under its own role, limited to the tables, streams, buckets and secrets it uses. Click Router SHALL NOT be able to change routes or certificates.

#### Scenario: Click Router writes a certificate
- **WHEN** a process with Click Router's role tries to write to the certificates table
- **THEN** AWS refuses it

#### Scenario: Unrelated secret
- **WHEN** a process with the icon worker's role reads the database password
- **THEN** AWS refuses it

### Requirement: Secrets are not in plain settings
Passwords, tokens and keys SHALL be kept in AWS Secrets Manager and SHALL NOT appear in task definitions, instance startup scripts or Terraform variable files.

#### Scenario: Task definitions inspected
- **WHEN** the environment's task definitions and the ClickHouse instance's startup script are read
- **THEN** they contain references to secrets and no secret values

### Requirement: Encryption at rest
Databases, streams, tables, search data, file systems, disks and buckets SHALL be encrypted at rest.

#### Scenario: Stores inspected
- **WHEN** the environment's data stores are inspected
- **THEN** each reports encryption as enabled

### Requirement: Static sites
The dashboard, admin panel and landing page SHALL be served over HTTPS from their own addresses with the security headers they have elsewhere. Their files SHALL be readable only through those addresses.

#### Scenario: Deep link
- **WHEN** a user opens a dashboard page's address directly
- **THEN** the dashboard loads on that page

#### Scenario: Missing file
- **WHEN** a script file that does not exist is requested
- **THEN** the answer is a 404, not the start page

#### Scenario: Direct bucket access
- **WHEN** a client requests a site's file from the bucket itself
- **THEN** access is denied

#### Scenario: Admin panel
- **WHEN** the admin panel is opened
- **THEN** it cannot be framed and asks not to be indexed, as on Hetzner

### Requirement: Private buckets
No bucket SHALL allow public access. Route images SHALL be readable by the dashboard's users through the images address, and notification templates only by the notification worker.

#### Scenario: Route icon
- **WHEN** the dashboard shows a route's icon
- **THEN** it loads from the images address

#### Scenario: Template requested
- **WHEN** a client requests a notification template from any public address
- **THEN** it is refused

### Requirement: Analytics data outlives its server
Replacing the ClickHouse instance SHALL keep its data. When the instance's hardware fails, it SHALL be recovered automatically.

#### Scenario: Instance replaced
- **WHEN** the ClickHouse instance is replaced
- **THEN** all analytics from before the replacement are available

#### Scenario: Redirects during the outage
- **WHEN** ClickHouse is unavailable
- **THEN** links keep redirecting
