# figure-colours Specification Delta

## MODIFIED Requirements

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
