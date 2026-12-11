# email-delivery Specification

## Purpose
Defines how Shortas selects an email provider and hands outgoing notification emails to it, so that misconfiguration is caught at startup and a provider can recognize retried emails.

## Requirements

### Requirement: Email provider selection
The system SHALL send email through SMTP when the email provider is `smtp` and through AWS SES when it is `ses` or not set. Any other value, including an empty one, SHALL stop the Management API and the notification worker from starting, with an error that names the value and lists the supported ones.

#### Scenario: SMTP selected
- **WHEN** a service starts with the provider set to `smtp`
- **THEN** it sends email through the configured SMTP server

#### Scenario: Provider not set
- **WHEN** a service starts without an email provider setting
- **THEN** it sends email through AWS SES

#### Scenario: Unsupported provider
- **WHEN** a service starts with the provider set to `resend`
- **THEN** it exits with an error that names `resend` and lists `smtp` and `ses`

#### Scenario: Empty provider
- **WHEN** a service starts with the provider set to an empty string
- **THEN** it exits with an error that lists `smtp` and `ses`

### Requirement: Notification worker starts with its own settings
The notification worker SHALL start when the settings it uses are valid: database, object storage, message broker and email. It SHALL NOT require settings that only the Management API uses.

#### Scenario: No domain TXT secret
- **WHEN** the notification worker starts without a domain TXT secret
- **THEN** it starts and delivers notifications

### Requirement: Limited notification retries
When delivering a notification fails, the system SHALL try again after the configured delay, up to the configured maximum number of retries. When the last retry fails, it SHALL move the notification to the dead queue and stop trying.

#### Scenario: Delivery keeps failing
- **WHEN** the maximum is 5 retries and every attempt to deliver a notification fails
- **THEN** it is attempted 6 times in total and then kept in the dead queue

#### Scenario: Delivery recovers
- **WHEN** an attempt fails and a retry within the limit succeeds
- **THEN** the notification is not attempted again and does not reach the dead queue

### Requirement: Idempotency key on notification emails
Every notification email sent over SMTP SHALL carry a `Resend-Idempotency-Key` header. Its value SHALL be the same for every attempt to deliver one notification event, and different for different events.

#### Scenario: Retried event
- **WHEN** an email was sent for an event, a later step failed, and the event is processed again
- **THEN** the second email carries the same key as the first

#### Scenario: Separate events
- **WHEN** the same person is invited to the same workspace twice, as two events
- **THEN** the two emails carry different keys

#### Scenario: Provider that ignores the key
- **WHEN** the SMTP server does not support the idempotency header
- **THEN** the email is still sent

### Requirement: Retried emails are identical
Every attempt to deliver one notification event over SMTP SHALL produce a message with the same headers and body, as long as the recipient's address, the sender address and the template have not changed. The `Date` header SHALL be the time the event occurred.

#### Scenario: Retry after a delay
- **WHEN** an event is processed again 30 seconds after its first attempt
- **THEN** both messages are identical and their `Date` is the time the event occurred
