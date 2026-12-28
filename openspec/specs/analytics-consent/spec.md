# analytics-consent Specification

## Purpose
Lets Shortas measure visits to its landing page while leaving the decision to each visitor: nothing is measured before they agree, and they can change their mind at any time.

## Requirements

### Requirement: Nothing before consent
Until a visitor accepts analytics, the landing page SHALL send no request to Google and set no analytics cookie. Leaving the banner open, scrolling or using the page SHALL NOT count as consent.

#### Scenario: First visit
- **WHEN** a visitor opens the landing page for the first time and scrolls through it without choosing
- **THEN** no request goes to Google and no analytics cookie exists

#### Scenario: Reject
- **WHEN** a visitor rejects analytics
- **THEN** no request goes to Google, on this visit or later ones while the choice lasts

### Requirement: Consent banner
A visitor without a valid choice SHALL see a banner that says what analytics is used for and that Google receives the data, and links to the cookie policy. It SHALL offer "Accept" and "Reject" in the same place, size and prominence.

#### Scenario: Choosing
- **WHEN** a visitor sees the banner
- **THEN** rejecting takes as many clicks as accepting

#### Scenario: Page stays usable
- **WHEN** the banner is open
- **THEN** the visitor can read, scroll and use the page, and "Start free" in the header is not covered

### Requirement: Banner works for everyone
The banner SHALL be usable with the keyboard alone and with a screen reader, and SHALL fit a 360px wide screen without scrolling sideways.

#### Scenario: Keyboard
- **WHEN** a visitor moves through the page with Tab
- **THEN** they reach the banner's link and buttons, each with a visible focus

#### Scenario: Screen reader
- **WHEN** a screen reader user opens the page
- **THEN** the banner is found as a named region near the start of the page

### Requirement: The choice is remembered
The visitor's choice SHALL be kept in their browser for 6 months, whether they accepted or rejected. After that, or when the purposes or recipients change, they SHALL be asked again.

#### Scenario: Second visit
- **GIVEN** a visitor who rejected a month ago
- **WHEN** they open the landing page
- **THEN** there is no banner

#### Scenario: Choice expired
- **GIVEN** a visitor who accepted 7 months ago
- **WHEN** they open the landing page
- **THEN** the banner is shown and nothing is measured until they choose

#### Scenario: Storage not available
- **GIVEN** a browser that does not let the page store anything
- **WHEN** a visitor makes a choice
- **THEN** it applies until they leave the page, without an error

### Requirement: Changing the choice
The landing page footer SHALL have a "Cookie settings" control that opens the banner again and shows the current choice. The cookie policy SHALL lead to it.

#### Scenario: Withdraw consent
- **GIVEN** a visitor who accepted analytics
- **WHEN** they open "Cookie settings" and reject
- **THEN** measuring stops at once and the analytics cookies are deleted

#### Scenario: Accept later
- **GIVEN** a visitor who rejected analytics
- **WHEN** they open "Cookie settings" and accept
- **THEN** measuring starts without reloading the page

#### Scenario: From the cookie policy
- **WHEN** a visitor follows the link to the settings in the cookie policy
- **THEN** the landing page opens with the banner shown

### Requirement: What is measured
After consent, the landing page SHALL measure page views with their source, and clicks on the calls to action that lead to signing up or buying a plan, including which plan. It SHALL NOT send names, email addresses or other details that identify a person.

#### Scenario: Visitor from a campaign
- **GIVEN** a visitor who accepted analytics and arrived with campaign parameters in the address
- **WHEN** they click "Get Agency"
- **THEN** the click is measured with the plan and belongs to a visit from that campaign

### Requirement: No advertising use
Google Analytics SHALL run without advertising features, ad personalization or linking across sites.

#### Scenario: After accepting
- **WHEN** a visitor accepts analytics
- **THEN** no advertising cookie is set, and advertising storage is reported to Google as denied

### Requirement: Cookies stay on the landing page
Analytics cookies SHALL be limited to the landing page's own host and SHALL last no longer than the visitor's choice. Browsers SHALL NOT send them to the dashboard, the API, the guide or short link domains.

#### Scenario: On to the dashboard
- **GIVEN** a visitor who accepted analytics
- **WHEN** they click "Start free" and the dashboard opens
- **THEN** requests to the dashboard and the API carry no analytics cookie

### Requirement: Only on the landing page
The dashboard, admin panel, sign-in pages, customer guide and policy pages SHALL NOT load Google Analytics.

#### Scenario: Policy page after accepting
- **GIVEN** a visitor who accepted analytics
- **WHEN** they open the privacy policy
- **THEN** no request goes to Google

### Requirement: Turned on per environment
Analytics SHALL run only in an environment with a configured measurement ID. Without one, there SHALL be no banner, no "Cookie settings" and no request to Google.

#### Scenario: Local setup
- **WHEN** a developer opens the landing page of a setup without a measurement ID
- **THEN** no banner is shown

#### Scenario: Template value
- **GIVEN** an environment whose measurement ID is still the template `G-XXXXXXXXXX`
- **WHEN** a visitor opens the landing page
- **THEN** no banner is shown and no request goes to Google

### Requirement: Policies name Google Analytics
In the release that adds analytics, the privacy policy SHALL name Google as a recipient, the purpose, the period and possible transfer outside the EU. The cookie policy SHALL list the analytics cookies and the stored choice.

#### Scenario: Reading about analytics
- **WHEN** a visitor follows the banner's link to the cookie policy
- **THEN** they find each analytics cookie with its purpose and how long it lasts
