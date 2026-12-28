# Spec Delta

## ADDED Requirements

### Requirement: Names of event fields
Events and refunds SHALL use the fields `event_id`, `external_id`, `click_id`, `refund_id` and `occurred_at`, besides `key`, `step`, `value`, `currency` and `test`. The script's step call SHALL take its options under the same names. Answers and errors SHALL use these names too.

#### Scenario: Server event
- **WHEN** a server sends a valid step event with `click_id` and `external_id`
- **THEN** the event is attributed to that click, and the answer contains `event_id`

#### Scenario: Step call in a page
- **WHEN** a page reports a step with the option `external_id`
- **THEN** the event is stored with that external ID, and the same ID reported again counts once

#### Scenario: Refund without its ID
- **WHEN** a server sends a refund without `refund_id`
- **THEN** the event is rejected and the answer names `refund_id`
