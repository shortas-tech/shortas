# Spec Delta

## ADDED Requirements

### Requirement: Country statistics ignore cities
Statistics by country SHALL count each country's clicks as one, whether or not a city is recorded for them. Recording cities SHALL NOT change a country's totals, its rank, or how many entries are returned for it.

#### Scenario: Several cities in one country
- **WHEN** a route has 30 clicks from Berlin, 12 from Munich, 8 from Germany without a city, and 40 from France
- **THEN** the geographic statistics have one entry for Germany with 50 clicks and one for France with 40, in that order

#### Scenario: Many cities
- **WHEN** a workspace has clicks from 150 German cities and 5 clicks from Portugal
- **THEN** Germany's entry has all its clicks, and Portugal's has 5

#### Scenario: Visitor seen in two cities
- **WHEN** one IP address has clicks recorded in Berlin and later in Munich on the same day
- **THEN** it counts as one unique IP for Germany

## MODIFIED Requirements

### Requirement: Breakdowns keep every dimension value
A breakdown by browser and version, device and operating system, destination, country, traffic source, or variant SHALL report each value combination of its clicks separately, with that combination's own counts. Values SHALL NOT be merged into one another over time.

#### Scenario: Browser versions stay separate
- **WHEN** a route receives 30 clicks from Chrome 120 and 20 from Chrome 121 on the same day
- **THEN** the browser breakdown shows Chrome 120 with 30 clicks and Chrome 121 with 20 clicks, before and after storage merges

#### Scenario: Destinations stay separate
- **WHEN** a route sends 10 clicks to destination A and 5 to destination B on the same day
- **THEN** the destination breakdown shows A with 10 clicks and B with 5 clicks

#### Scenario: Sources stay separate
- **WHEN** a route receives 12 clicks from `news.example.com` and 8 from `blog.example.com` on the same day, stored in several batches
- **THEN** the source breakdown shows `news.example.com` with 12 clicks and `blog.example.com` with 8, before and after storage merges
