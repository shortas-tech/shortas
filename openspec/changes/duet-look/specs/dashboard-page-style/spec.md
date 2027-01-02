# Spec Delta

## MODIFIED Requirements

### Requirement: Green and red carry a meaning
Dashboard pages SHALL use red only for a fall against an earlier period, a bad status, an error or a destructive action, and SHALL always pair it with a word or sign. They SHALL use green only for revenue. A rise and a good status SHALL have the normal text colour, with their sign or word.

#### Scenario: Net revenue
- **WHEN** the Dashboard shows net revenue
- **THEN** the amount is lime, the colour of revenue on every page

#### Scenario: Falling clicks
- **WHEN** clicks fell by 12% against the preceding period
- **THEN** the change is red and shows a downward sign with "12%"

#### Scenario: Rising clicks
- **WHEN** clicks rose by 12% against the preceding period
- **THEN** the change has the normal text colour and shows an upward sign with "12%"

#### Scenario: Good status
- **WHEN** a route is shown as Active
- **THEN** the word "Active" has the normal text colour
