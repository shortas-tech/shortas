# Spec Delta

## ADDED Requirements

### Requirement: API reference for customers
The guide SHALL have a section about the API that explains keys and describes every request that accepts them, with its fields, an example and its answer. It SHALL say at the top which plans include API access. It SHALL NOT link to the generated reference or describe requests that refuse keys.

#### Scenario: First request
- **WHEN** a developer on Pro follows the first page of the section
- **THEN** they create a key, find the address of the API, and create a link with one command

#### Scenario: Looking for the generated reference
- **WHEN** a reader looks through the section
- **THEN** they find no link to Swagger and no request that only staff or the dashboard can make

### Requirement: API reference stays complete
A change that makes the described requests differ from those that accept keys SHALL be refused before it is merged.

#### Scenario: Undocumented request
- **WHEN** a pull request lets keys use another request without describing it in the guide
- **THEN** its checks fail and name the request

#### Scenario: Description of a removed request
- **WHEN** a pull request describes a request that doesn't accept keys
- **THEN** its checks fail and name the request

### Requirement: Safe use of keys
The guide SHALL say that keys belong on servers and never in web pages or apps, and what to do when a key has leaked.

#### Scenario: Leaked key
- **WHEN** a customer looks up what to do about a leaked key
- **THEN** they learn how to rotate it without the overlap or revoke it
