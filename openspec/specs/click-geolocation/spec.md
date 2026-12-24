# click-geolocation Specification

## Purpose
Defines how a visitor's country and city are determined from their IP address, for choosing a destination and for the recorded click, and what happens when they are only partly known or not known at all.

## Requirements

### Requirement: Routing and analytics agree on the country
The country used to choose a click's destination and the country recorded for that click SHALL come from the same release of the same geolocation source. IPv4 and IPv6 addresses SHALL be treated alike.

#### Scenario: Country rule
- **GIVEN** a link that sends visitors from Germany to a German page
- **WHEN** a visitor clicks it from an address the source places in Germany
- **THEN** they are sent to the German page, and the click is recorded with country `de`

### Requirement: Clicks record the visitor's city
The system SHALL record a click's city by its English name in the raw click, when the geolocation source knows it for the visitor's IP address. It SHALL NOT guess a city from the country, nor record a blank name.

#### Scenario: City known
- **WHEN** a click comes from an address the source places in Berlin, Germany
- **THEN** it is recorded with country `de` and location `Berlin`, and its Clickstream row shows Berlin

#### Scenario: Only the country known
- **WHEN** a click comes from an address the source places in the United Kingdom without a city
- **THEN** it is recorded with country `gb`, and its location is unknown

#### Scenario: Blank city name
- **WHEN** the source gives a city name made only of spaces
- **THEN** the location is unknown

### Requirement: Unknown places never cost a click
A visitor whose place cannot be determined SHALL still be redirected, as a visitor who matches no country rule, and their click SHALL still be recorded, with country and location unknown.

#### Scenario: Private address
- **WHEN** a click comes from `192.168.1.1` on a link with a rule for Germany
- **THEN** the visitor gets the destination for visitors who match no rule, and the click is recorded with an unknown country and location

### Requirement: Services need their database to start
The router and the tracker SHALL NOT start without a readable geolocation database, and SHALL name the file they could not read.

#### Scenario: Missing file
- **WHEN** either service starts and the configured database file does not exist
- **THEN** it stops with an error containing the file's path
