# Spec Delta

## Purpose

Defines how the dashboard's notification bell counts unread notifications and when they stop counting, so the badge reflects only what still needs the user's attention.

## ADDED Requirements

### Requirement: Opening the bell reads informational notifications
When the user opens the notification panel, the dashboard SHALL mark every unread notification shown that asks for no action as read, and the unread badge SHALL stop counting it. The read state SHALL persist, so the badge stays clear after a reload or on another device.

#### Scenario: Joined notification is read on open
- **WHEN** the bell shows a badge of 1 for "Bob joined "Marketing"" and the user opens the panel
- **THEN** the badge disappears, and it does not come back after the page is reloaded

#### Scenario: Already read notifications stay listed
- **WHEN** the user opens the panel again after reading a joined notification
- **THEN** the notification is still listed and is not counted in the badge

#### Scenario: Marking read fails
- **WHEN** the user opens the panel and the request to mark a notification read fails
- **THEN** the panel still opens without an error message, and the notification counts as unread on the next refresh

### Requirement: Pending invitations stay unread until answered
Opening the notification panel SHALL NOT mark a pending invitation read. A pending invitation SHALL keep counting in the unread badge until the user accepts or declines it.

#### Scenario: Panel opened with a pending invitation
- **WHEN** the user has one pending invitation and one joined notification, and opens the panel
- **THEN** the badge shows 1 for the invitation

#### Scenario: Invitation answered
- **WHEN** the user accepts or declines the pending invitation
- **THEN** it no longer counts in the badge
