# api-format Specification

## MODIFIED Requirements

### Requirement: Unknown query parameters are refused
A request with a query parameter it doesn't know SHALL be refused with 400 naming the parameter and the known ones.

#### Scenario: Misspelled workspace filter
- **WHEN** an administrator lists routes with `workspaceId` instead of `workspace_id`
- **THEN** the answer is 400 naming `workspaceId`, and no routes of other workspaces are returned

#### Scenario: Workspace as a parameter
- **WHEN** a workspace's statistics are requested with an additional `workspace_id` parameter
- **THEN** the answer is 400 naming `workspace_id`, because the path already names the workspace
