# Spec Delta

## MODIFIED Requirements

### Requirement: Agencies section
The landing page SHALL have a section for agencies reachable at `#agencies`. It SHALL explain that each client can have a separate workspace, that links can use the client's own domain, and that teammates and clients can be invited with roles. It SHALL say how many workspaces and domains the Agency plan includes and lead to pricing.

#### Scenario: Separate clients
- **WHEN** an agency reads the section
- **THEN** they learn that each client's links and analytics can be kept in a separate workspace

#### Scenario: Plan for agencies
- **WHEN** an agency reads the section
- **THEN** they learn that the Agency plan includes 50 workspaces and 50 custom domains, and can go to pricing

### Requirement: Pro features are marked outside pricing
Wherever the landing page promotes a feature that Free does not include, it SHALL say that the feature is part of Pro and Agency.

#### Scenario: Hero promises sales figures
- **WHEN** a visitor reads the hero's promise about sales
- **THEN** the hero says that conversion tracking is included in Pro and Agency

### Requirement: FAQ
The landing page SHALL have an FAQ reachable at `#faq`. It SHALL answer what happens when a subscription is cancelled, how to change between paid plans, what happens above the monthly click limit and the other limits, whose plan applies in a shared workspace, and how payment works.

#### Scenario: Over the click limit
- **WHEN** a visitor reads what happens above the monthly click limit
- **THEN** they learn that links keep redirecting and clicks keep being recorded, and that analytics are paused until the next month or an upgrade

#### Scenario: Cancelling
- **WHEN** a visitor reads what happens when they cancel a paid plan
- **THEN** they learn that the plan lasts until the paid period ends, and that links, domains and workspaces above the Free limits are then suspended, not deleted

#### Scenario: Changing plan
- **WHEN** a visitor reads how to change between Pro and Agency
- **THEN** they learn that an upgrade applies at once and is charged for the rest of the month, and that a downgrade applies at the next renewal

#### Scenario: Shared workspace
- **WHEN** a visitor reads whether invited people need to pay
- **THEN** they learn that the workspace owner's plan applies, except for AI assistants, which need a paid plan for each person who connects one

#### Scenario: Keyboard use
- **WHEN** a visitor moves through the FAQ with the keyboard only
- **THEN** they can reach, open and close every question
