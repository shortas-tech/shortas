# Spec Delta

## ADDED Requirements

### Requirement: Leading conversion figures
Conversion analytics SHALL give Conversions and Net revenue more prominence than Conversion rate, Average value and Revenue per click, and SHALL show all of them before the trends.

#### Scenario: Open a conversion
- **WHEN** a member opens the analytics of a conversion with revenue
- **THEN** Conversions and Net revenue are the largest figures, and all five come before the trends

### Requirement: Trends share one section
The conversions, conversion rate and net revenue trends SHALL be shown together in one section as separate plots over the same dates, each with its own scale.

#### Scenario: Compare trends
- **WHEN** a member looks at the trends for 30 days
- **THEN** three plots cover the same 30 days, and each axis shows one unit
