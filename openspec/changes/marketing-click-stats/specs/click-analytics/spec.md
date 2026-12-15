# Spec Delta

## MODIFIED Requirements

### Requirement: Breakdowns keep every dimension value
A breakdown by browser and version, device and operating system, destination, country and location, traffic source, or variant SHALL report each value combination of its clicks separately, with that combination's own counts. Values SHALL NOT be merged into one another over time.

#### Scenario: Browser versions stay separate
- **WHEN** a route receives 30 clicks from Chrome 120 and 20 from Chrome 121 on the same day
- **THEN** the browser breakdown shows Chrome 120 with 30 clicks and Chrome 121 with 20 clicks, before and after storage merges

#### Scenario: Destinations stay separate
- **WHEN** a route sends 10 clicks to destination A and 5 to destination B on the same day
- **THEN** the destination breakdown shows A with 10 clicks and B with 5 clicks

#### Scenario: Sources stay separate
- **WHEN** a route receives 12 clicks from `news.example.com` and 8 from `blog.example.com` on the same day, stored in several batches
- **THEN** the source breakdown shows `news.example.com` with 12 clicks and `blog.example.com` with 8, before and after storage merges

### Requirement: Clicks can be found by click ID
Given the click ID that was added to a destination, the system SHALL find that click's workspace, route, time, dimensions, traffic source and variant for conversion attribution.

#### Scenario: Attribution lookup
- **WHEN** a conversion arrives carrying the click ID of a click made 3 days earlier
- **THEN** the click is found and its route, country, device, OS and browser are attributed to the conversion

#### Scenario: Variant attributed
- **WHEN** a conversion arrives carrying the click ID of a click that variant B served
- **THEN** the conversion is attributed to variant B of the click's route

## ADDED Requirements

### Requirement: Dimensions added later report their start
For a click dimension that began being recorded after clicks were already stored, statistics SHALL report the date recording began. A breakdown by that dimension SHALL count clicks made before that date as not recorded, never as one of the dimension's values.

#### Scenario: Older clicks in a source breakdown
- **WHEN** a breakdown by traffic source covers 40 clicks made before sources were recorded and 60 made after
- **THEN** it reports 40 clicks as not recorded and splits only the other 60 among sources
