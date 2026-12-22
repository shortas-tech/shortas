# Spec Delta

## ADDED Requirements

### Requirement: Next check time is recorded
When a domain's status is published after a check, the time of its next scheduled check SHALL be stored with the domain and returned wherever the domain's last check time is. A status without that time SHALL still be applied, and SHALL clear the stored time.

#### Scenario: Failed domain
- **WHEN** a check of `go.example.com` fails and the next check is scheduled 5 minutes later
- **THEN** the domain is stored as failed with that next check time

#### Scenario: Status without a next check
- **WHEN** a published status carries no next check time
- **THEN** the status and reason are stored and the domain has no next check time
