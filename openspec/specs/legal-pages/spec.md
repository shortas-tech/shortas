# legal-pages Specification

## Purpose
Tells visitors and customers under which terms Shortas is offered, what data it handles and which cookies it uses, on public pages that stay reachable in every version users agreed to.

## Requirements

### Requirement: Policy pages
The landing site SHALL publish the Terms at `/terms/`, the privacy policy at `/privacy/`, the cookie policy at `/cookies/` and the data processing agreement at `/dpa/`. Each SHALL be readable without signing in and without JavaScript.

#### Scenario: Open the privacy policy
- **WHEN** a visitor who is not signed in opens `/privacy/`
- **THEN** the full privacy policy is shown

#### Scenario: JavaScript is off
- **WHEN** a visitor with JavaScript turned off opens `/terms/`
- **THEN** the full text of the Terms is shown

#### Scenario: Phone
- **WHEN** a visitor opens a policy page on a 360px wide screen
- **THEN** the page itself does not scroll sideways, and a wide table scrolls within its own area

### Requirement: Versions of policy pages
Each policy page SHALL show its version and the date from which it applies. Every version of the Terms that users could accept SHALL stay readable at an address of its own.

#### Scenario: Current version
- **WHEN** a visitor opens the Terms
- **THEN** they see the version, its date and links to earlier versions, if there are any

#### Scenario: Earlier version
- **GIVEN** the Terms were replaced by a new version
- **WHEN** a user opens the address of the version they accepted
- **THEN** they see the text as it was then, marked as replaced, with a link to the current one

### Requirement: Privacy policy content
The privacy policy SHALL name the company responsible, a privacy contact, the kinds of data handled, why, how long each is kept, who else receives it, and people's rights. It SHALL tell apart the data of customers and the data of people who click customers' links.

#### Scenario: Someone who clicked a link
- **WHEN** a person who clicked a short link reads the privacy policy
- **THEN** they learn that their IP address, approximate location, device and browser are recorded, for how long, and that the owner of the link decides about this data

#### Scenario: Asking for deletion
- **WHEN** a user wants their account data deleted
- **THEN** the policy names an email address for the request

### Requirement: Cookie policy content
The cookie policy SHALL list every cookie and every entry in browser storage that Shortas sites set, with its purpose and how long it lasts. It SHALL also describe the cookie that the conversion script sets on customers' websites.

#### Scenario: Conversion script
- **WHEN** a customer reads the cookie policy
- **THEN** they learn what the script's cookie is for, how long it lasts, and that asking their own visitors for consent is up to them

### Requirement: Data processing agreement content
The data processing agreement SHALL describe the processing Shortas does for its customers and list the companies it uses for that, with their purpose and location. The Terms SHALL make it part of the contract.

#### Scenario: Agency checks subprocessors
- **WHEN** an agency opens the data processing agreement
- **THEN** it finds the list of companies that process its visitors' data

### Requirement: Drafts are not published
Unless an environment is set to show drafts, a policy page SHALL NOT be reachable or linked to while its text is a draft, contains a placeholder, or names template company details.

#### Scenario: Company address is missing
- **GIVEN** the Terms still contain a placeholder for the company's address
- **WHEN** the landing site is built with the Terms marked as published
- **THEN** the build fails and names the placeholder

#### Scenario: Company is still the template
- **GIVEN** the company details are still marked as a template
- **WHEN** the landing site is built with a policy page marked as published
- **THEN** the build fails and says that the company details are missing

#### Scenario: Reading a draft
- **WHEN** a developer opens a draft policy page in the local development server, the local Docker stack or a test server that is set to show drafts
- **THEN** the page is shown with a visible notice that it is a draft

#### Scenario: Release while the texts are drafts
- **GIVEN** no policy page is marked as published, and the environment is not set to show drafts
- **WHEN** the landing site is released
- **THEN** it has no policy pages and no links to them

### Requirement: Guide links to the policies
Every page of the customer guide SHALL link to the published Terms and privacy policy in environments that have a landing site.

#### Scenario: From the guide
- **WHEN** a reader reaches the end of a page of the guide
- **THEN** they can open the Terms and the privacy policy
