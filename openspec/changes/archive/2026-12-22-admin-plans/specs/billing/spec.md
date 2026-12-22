# Spec Delta

## ADDED Requirements

### Requirement: Linked plans cannot be deleted
While billing is configured, a plan linked to a payment product SHALL NOT be deleted, even when no user is on it.

#### Scenario: Delete a linked plan
- **GIVEN** plan `pro` linked to a Polar product, with no users on it
- **WHEN** a system admin tries to delete it
- **THEN** the deletion is refused and the message says that the plan is linked to a payment product

#### Scenario: Billing not configured
- **GIVEN** a deployment without billing, and a plan that is not the default and has no users
- **WHEN** a system admin deletes it
- **THEN** the plan is deleted
