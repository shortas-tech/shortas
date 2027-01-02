# figure-colours Specification

## Purpose
Gives clicks and revenue one colour each on every surface, so that people can tell at a glance which of the two a figure or chart shows.

## Requirements

### Requirement: Clicks and revenue each have one colour
The landing page, the dashboard, the admin panel and the guide's diagrams SHALL draw clicks in petrol and revenue in lime, in figures, bars and charts alike. Sessions, visitors, human and bot clicks count as clicks. In the dark theme both SHALL use lighter shades of the same colours.

#### Scenario: Dashboard and landing page
- **WHEN** a visitor compares the landing page's example report with their own Dashboard
- **THEN** clicks have the same colour on both, and so does revenue

#### Scenario: Dark theme
- **WHEN** a member switches the dashboard to the dark theme
- **THEN** clicks are light petrol and revenue is light lime

### Requirement: The two colours mean nothing else
In the dashboard, the admin panel and the guide, petrol and lime SHALL NOT mark statuses, rises, falls, buttons or plans. Conversions and other counts SHALL have the normal text colour. Petrol MAY also be used for links in text, the focus indicator and the selected choice.

The landing page MAY also use both colours as brand accents: in headings, labels, icons, buttons, the lines on top of a frame, the marking of a plan and the steps of its example funnel. In its examples clicks SHALL still be petrol and revenue lime, and neither colour SHALL be used for the other.

#### Scenario: Conversions
- **WHEN** a page of the dashboard shows a number of conversions beside clicks and revenue
- **THEN** the conversions have the normal text colour

#### Scenario: Verified domain
- **WHEN** a domain is shown as Verified
- **THEN** its label is not lime or green

#### Scenario: Accents on the landing page
- **WHEN** a visitor looks at the hero, with its accented heading and its example report
- **THEN** the clicks in the report are petrol, the revenue is lime, and the number of conversions has the normal text colour

### Requirement: Figures are clear without colour
Every figure and chart of clicks or revenue SHALL be named in words. Every bar SHALL show its value as text beside or inside it. Lines in a chart SHALL have a contrast of at least 3:1 against their background.

#### Scenario: Revenue bar in the light theme
- **WHEN** a member who cannot tell the two colours apart looks at a revenue bar
- **THEN** its amount with the currency stands next to it, under a heading that says revenue

### Requirement: One look from sign-up to dashboard
The landing page, the sign-in pages, the dashboard, the admin panel and the guide SHALL use the same typefaces, text colours and main button colour.

#### Scenario: Start free
- **WHEN** a visitor chooses "Start free" on the landing page and reaches the registration form
- **THEN** the form's heading, text and main button look like those of the landing page
