# routing-variants Specification

## Purpose

Records which variant of a conditional route served each click, and reports clicks and conversions per variant, so marketers can compare the branches of a split or targeting rule.

## Requirements

### Requirement: Clicks record their variant
A click on a route with conditional routing SHALL record as its variant the key of the branch (rule) that matched it. When no rule matched, it SHALL record the default variant. A click on a route without conditional routing SHALL record no variant. The click SHALL still be counted under its parent route.

#### Scenario: A/B split
- **WHEN** a route splits traffic at random between branches A and B, and a click is sent to branch B
- **THEN** the click is counted under the parent route with variant B

#### Scenario: No rule matched
- **WHEN** a click on a conditional route matches none of its rules and goes to the route's own destination
- **THEN** the click's variant is default

#### Scenario: Plain route
- **WHEN** a click is made on a route without conditional routing
- **THEN** the click has no variant and appears in no variant breakdown

### Requirement: Clicks by variant
Variant statistics SHALL report, for each variant of a route, its clicks, unique clicks, distinct visitors and share of the route's clicks. They SHALL follow the same period filter and accuracy rules as the other click statistics.

#### Scenario: Uneven split
- **WHEN** a route sends 600 clicks to variant A and 400 to variant B in a week
- **THEN** its variant breakdown shows A with 600 clicks (60%) and B with 400 clicks (40%)

### Requirement: Conversions by variant
For a route with variants, conversion statistics SHALL report each variant's conversions, conversion rate, and revenue per currency. They SHALL use the same definitions of trackable clicks, attribution and incomplete dates as the route's overall conversion figures.

#### Scenario: Comparing variants
- **WHEN** variant A has 500 trackable clicks and 25 converting clicks, and variant B has 500 and 40
- **THEN** A's conversion rate is 5% and B's is 8%

### Requirement: Variants in route analytics
The analytics of a route with conditional routing SHALL show a Variants section listing each variant by its branch's destination, and the default variant by the route's own destination, with its clicks and share. When the workspace tracks conversions, the section SHALL also show each variant's conversions and rate. A variant whose branch no longer exists SHALL be shown as a removed branch. Routes without conditional routing SHALL NOT show the section.

#### Scenario: Route with a split
- **WHEN** a member opens the analytics of a route that splits traffic between two branches
- **THEN** the Variants section lists both branches' destinations with their clicks, share, conversions and rate

#### Scenario: Branch removed
- **WHEN** a branch that received clicks in the period has since been removed from the route
- **THEN** its clicks are still listed, as a removed branch

### Requirement: Variant data begins at its launch
Clicks recorded before variants were captured SHALL NOT be reported under the default variant. When the selected period starts before that date, the Variants section SHALL report those clicks as not recorded and say from which date variants are available.

#### Scenario: Older clicks
- **WHEN** a member views a period that starts before variants were captured
- **THEN** the earlier clicks appear as not recorded, not as default
