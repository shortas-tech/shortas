# mcp-server Delta

## MODIFIED Requirements

### Requirement: Conditional rules
A link's conditional rules SHALL each have a destination and at least one criterion: countries (two-letter codes), languages (two-letter codes), operating systems, browsers, devices, days of the week, days of the month, dates, or a percentage of the clicks that reach the rule. A rule SHALL match a click when all of its criteria match, on the same terms as the same rule set in the dashboard, including device types. Rules SHALL be checked in order and the first matching rule SHALL decide the destination; clicks matching no rule SHALL go to the link's destination. A link SHALL have at most 20 rules, and each rule destination SHALL be validated like the link's destination. Rules set in the dashboard that the tools cannot express SHALL be returned as stored, marked as such.

#### Scenario: First match wins
- **WHEN** a link has a rule for Android visitors in the US followed by a rule for all Android visitors, and an Android visitor from Germany clicks it
- **THEN** the visitor is redirected to the second rule's destination

#### Scenario: Too many rules
- **WHEN** `create_link` or `update_link` is called with more than 20 rules
- **THEN** the tool fails without changing anything and states the 20-rule maximum

#### Scenario: Device type in a rule
- **WHEN** a rule lists the device "Mobile" and a visitor clicks on an iPhone
- **THEN** the visitor is redirected to the rule's destination
