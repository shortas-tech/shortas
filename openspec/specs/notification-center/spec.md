# notification-center Specification

## Purpose
Defines how the dashboard's notification bell counts unread notifications and when they stop counting, so the badge reflects what the user has not seen yet.

## Requirements

### Requirement: Opening the bell reads every notification
When the user opens the notification panel, the dashboard SHALL mark every unread notification shown as read, whatever its kind, and the unread badge SHALL stop counting them. The read state SHALL persist, so the badge stays clear after a reload or on another device.

#### Scenario: Joined notification is read on open
- **WHEN** the bell shows a badge of 1 for "Bob joined "Marketing"" and the user opens the panel
- **THEN** the badge disappears, and it does not come back after the page is reloaded

#### Scenario: Invitation is read on open
- **WHEN** the user has one pending invitation and one joined notification, and opens the panel
- **THEN** the badge disappears and both notifications are marked read

#### Scenario: Already read notifications stay listed
- **WHEN** the user opens the panel again after reading a joined notification
- **THEN** the notification is still listed and is not counted in the badge

#### Scenario: Marking read fails
- **WHEN** the user opens the panel and the request to mark a notification read fails
- **THEN** the panel still opens without an error message, and the notification counts as unread on the next refresh

### Requirement: Read invitations stay answerable
A pending invitation that has been read SHALL still offer Accept and Decline in the notification panel until the user answers it.

#### Scenario: Invitation answered after being read
- **WHEN** the user opens the panel, which reads a pending invitation, and then accepts it
- **THEN** the user joins the workspace and the invitation no longer offers Accept or Decline
