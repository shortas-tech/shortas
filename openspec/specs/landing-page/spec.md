# landing-page Specification

## Purpose

Defines what the public landing page tells visitors and where it leads them, so that marketing teams and small agencies understand what hosted Shortas does for them and can sign up or contact sales.

## Requirements

### Requirement: Hero states the benefit
The hero SHALL state that Shortas shows which links bring in sales, in words a marketer understands. It SHALL NOT lead with the technology Shortas is built with or with self-hosting.

#### Scenario: First impression
- **WHEN** a visitor opens the landing page
- **THEN** the main heading is about knowing which links bring in sales, and the hero mentions neither Rust nor deployment

#### Scenario: Hero example
- **WHEN** a visitor looks at the hero's illustration
- **THEN** they see a branded short link with its clicks, conversions and revenue

### Requirement: Sections in buying order
The landing page SHALL present its sections in this order: hero, conversion tracking, agencies, features, AI assistants, how it works, pricing, FAQ, closing call to action, footer.

#### Scenario: Reading down the page
- **WHEN** a visitor scrolls from top to bottom
- **THEN** they meet the sections in that order

### Requirement: Conversion tracking section
The landing page SHALL have a conversion tracking section reachable at `#conversions`. It SHALL explain that customers can follow a link from click to sale, with a funnel, revenue net of refunds, and breakdowns by link, country and device. It SHALL be marked as included in Pro.

#### Scenario: Plan is clear
- **WHEN** a visitor reads the conversion tracking section
- **THEN** they see that it is part of the Pro plan

#### Scenario: How it is installed
- **WHEN** a visitor reads the conversion tracking section
- **THEN** they learn that it needs a script on their website or requests from their server

### Requirement: Agencies section
The landing page SHALL have a section for agencies reachable at `#agencies`. It SHALL explain that each client can have a separate workspace, that links can use the client's own domain, and that teammates and clients can be invited with roles. It SHALL say how many workspaces and domains the Agency plan includes and lead to pricing.

#### Scenario: Separate clients
- **WHEN** an agency reads the section
- **THEN** they learn that each client's links and analytics can be kept in a separate workspace

#### Scenario: Plan for agencies
- **WHEN** an agency reads the section
- **THEN** they learn that the Agency plan includes 50 workspaces and 50 custom domains, and can go to pricing

### Requirement: Features section
The features section SHALL cover conditional routing, custom domains with automatic certificates, the QR code designer, click analytics and link checks. Each feature SHALL be described by what the customer can do with it.

#### Scenario: Conditional routing
- **WHEN** a visitor reads about conditional routing
- **THEN** they see that one link can lead to different pages by country, device or language, or by a percentage split

#### Scenario: QR codes
- **WHEN** a visitor reads about QR codes
- **THEN** they see that colors, dot style and a logo can be chosen

### Requirement: AI assistants section
The landing page SHALL have an AI assistants section reachable at `#ai`. It SHALL name supported assistants, link to the dashboard's AI assistants page, and be marked as included in Pro. It SHALL link to the setup guide once the guide has that page.

#### Scenario: Connect an assistant
- **WHEN** a visitor chooses to connect an assistant
- **THEN** they go to the dashboard's AI assistants page

#### Scenario: Guide page not published
- **WHEN** the guide's AI assistants page is still a draft
- **THEN** the landing page shows no link to it

### Requirement: Steps describe the hosted service
The "How it works" section SHALL describe starting with hosted Shortas in three steps: add a domain, create a link, see results. It SHALL NOT ask the visitor to install or deploy anything.

#### Scenario: Getting started
- **WHEN** a visitor reads how it works
- **THEN** they see the three steps in order, and none involves deploying software

### Requirement: FAQ
The landing page SHALL have an FAQ reachable at `#faq`. It SHALL answer what happens when a subscription is cancelled, how to change between paid plans, what happens above the monthly click limit and the other limits, whose plan applies in a shared workspace, and how payment works.

#### Scenario: Over the click limit
- **WHEN** a visitor reads what happens above the monthly click limit
- **THEN** they learn that links keep redirecting and clicks keep being recorded, and that analytics are paused until the next month or an upgrade

#### Scenario: Cancelling
- **WHEN** a visitor reads what happens when they cancel a paid plan
- **THEN** they learn that the plan lasts until the paid period ends, and that links, domains and workspaces above the Free limits are then suspended, not deleted

#### Scenario: Changing plan
- **WHEN** a visitor reads how to change between Pro and Agency
- **THEN** they learn that an upgrade applies at once and is charged for the rest of the month, and that a downgrade applies at the next renewal

#### Scenario: Shared workspace
- **WHEN** a visitor reads whether invited people need to pay
- **THEN** they learn that the workspace owner's plan applies, except for AI assistants, which need a paid plan for each person who connects one

#### Scenario: Keyboard use
- **WHEN** a visitor moves through the FAQ with the keyboard only
- **THEN** they can reach, open and close every question

### Requirement: Main calls to action
The primary call to action in the header, hero and closing section SHALL be "Start free". It and the Free plan's button SHALL lead to the register form of the configured dashboard, or into the dashboard when the visitor has a session. The hero SHALL also link to pricing, and the closing section SHALL also offer to contact sales at the configured address.

#### Scenario: Start free
- **WHEN** a visitor without a session clicks "Start free" in the header, hero or closing section
- **THEN** the register form appears without another click

#### Scenario: Free plan
- **WHEN** a visitor without a session clicks "Get started" on the Free plan
- **THEN** the register form appears without another click

#### Scenario: Start free with a session
- **WHEN** a visitor who is signed in to the dashboard clicks "Start free"
- **THEN** the dashboard opens

#### Scenario: Hero's second action
- **WHEN** a visitor clicks the hero's second call to action
- **THEN** the page scrolls to pricing

#### Scenario: Closing contact
- **WHEN** a visitor clicks "Contact sales" in the closing section
- **THEN** their email client opens a new message to the configured sales address

#### Scenario: Phone-width screen
- **WHEN** a visitor opens the page on a phone-width screen
- **THEN** "Start free" is visible without opening the menu

### Requirement: Navigation
The header SHALL link to the conversion tracking, agencies, features, pricing and FAQ sections and to the documentation, on desktop and in the mobile menu. Choosing a section link in the mobile menu SHALL close the menu.

#### Scenario: Mobile menu
- **WHEN** a visitor opens the mobile menu and chooses "FAQ"
- **THEN** the menu closes and the page scrolls to the FAQ

### Requirement: Footer
The footer SHALL group links to the product sections, contact and documentation, and to the published policy pages. Its documentation links SHALL lead only to pages for customers. It SHALL show the configured sales address.

#### Scenario: Contact from the footer
- **WHEN** a visitor looks for a contact in the footer
- **THEN** they find the sales address as a link that opens an email

#### Scenario: Policies from the footer
- **GIVEN** the policy pages are published
- **WHEN** a visitor looks at the footer
- **THEN** they find links to Terms, Privacy, Cookies and Data processing agreement

#### Scenario: Documentation in the footer
- **WHEN** a visitor looks at the documentation links in the footer
- **THEN** they find conversion tracking, the API and, once its page is published, AI assistants, and no link about the architecture

### Requirement: Honest claims
The landing page SHALL only claim what the hosted service does today. It SHALL NOT show customer logos, testimonials or usage figures that are not real, promise an uptime, or claim legal compliance. Figures in illustrations SHALL be marked as examples. It SHALL NOT name the provider of link checks.

#### Scenario: Example figures
- **WHEN** a visitor sees clicks, conversions or revenue in an illustration
- **THEN** the illustration is marked as an example

#### Scenario: Link checks
- **WHEN** a visitor reads about link checks
- **THEN** they see that destinations are checked for known threats, without a provider's name

### Requirement: Pro features are marked outside pricing
Wherever the landing page promotes a feature that Free does not include, it SHALL say that the feature is part of Pro and Agency.

#### Scenario: Hero promises sales figures
- **WHEN** a visitor reads the hero's promise about sales
- **THEN** the hero says that conversion tracking is included in Pro and Agency

### Requirement: Search and sharing metadata
The page's title, description and social preview SHALL describe Shortas for marketing teams. Its canonical and social addresses SHALL be `https://shortas.com/`, and the social preview SHALL include an image that loads from an absolute address.

#### Scenario: Shared link
- **WHEN** someone shares the landing page in a chat or social network
- **THEN** the preview shows the title, the description and an image

#### Scenario: Canonical address
- **WHEN** a search engine reads the page
- **THEN** the canonical address is `https://shortas.com/`

### Requirement: Works on small screens
The landing page SHALL fit a 360px wide screen without horizontal page scrolling. No text or control SHALL be cut off at the edge of its container, and example addresses SHALL NOT break in the middle of a word.

#### Scenario: Phone
- **WHEN** a visitor opens the page on a 360px wide screen
- **THEN** every section is readable without scrolling sideways

#### Scenario: Agencies example on a phone
- **WHEN** a visitor looks at the agencies example on a 360px wide screen
- **THEN** every member's address and role is fully visible

#### Scenario: Example address on a phone
- **WHEN** an example link's address does not fit on one line on a 360px wide screen
- **THEN** it wraps before a slash or a dot, or is shortened, not split inside a word

### Requirement: Hero example compares clicks with revenue
The hero's example SHALL list several links with the clicks and the revenue of each, and SHALL show both as proportions that can be compared across links at a glance. The most clicked link in the example SHALL NOT be the one that earned the most.

#### Scenario: Comparing links
- **WHEN** a visitor looks at the hero's example
- **THEN** they can see for each link how its clicks and its revenue compare with the other links, without choosing anything

#### Scenario: Changing the order
- **WHEN** a visitor sorts the example by clicks
- **THEN** the most clicked link moves to the top, and its revenue is still visible

### Requirement: Each feature is presented once
The features section SHALL present each feature in one place, with its name and what the customer can do with it. On wide screens every description SHALL be visible without interaction. On phone-width screens descriptions SHALL open and close under their feature's name, with the first one open.

#### Scenario: Wide screen
- **WHEN** a visitor reaches the features section on a wide screen
- **THEN** they can read every feature's description without clicking, and no feature appears twice

#### Scenario: Phone
- **WHEN** a visitor on a phone-width screen chooses a closed feature
- **THEN** its description opens directly under its name

#### Scenario: Screen reader on a phone
- **WHEN** a screen reader reaches a feature's name on a phone-width screen
- **THEN** it announces whether the description is open or closed

### Requirement: Readable text
Text on the landing page SHALL have a contrast ratio of at least 4.5:1 against its background, or 3:1 for large text, in light and dark sections alike.

#### Scenario: Small revenue figures
- **WHEN** a visitor reads a small revenue figure or change in an example
- **THEN** its contrast with the background behind it is at least 4.5:1

#### Scenario: Selected row
- **WHEN** a row in an example is highlighted
- **THEN** its secondary text still has a contrast of at least 4.5:1

### Requirement: Keyboard use
Every control on the landing page SHALL be reachable and usable with the keyboard alone, and SHALL show visibly when it has the focus.

#### Scenario: Moving through the page
- **WHEN** a visitor presses Tab from the top of the page to the bottom
- **THEN** every link and control gets a visible focus, and none that is hidden gets it

#### Scenario: Using an example
- **WHEN** a visitor focuses a control in an example and presses Enter
- **THEN** it does the same as a click

### Requirement: Only the hosted service is offered
The landing page SHALL NOT promote an open-source edition or self-hosting, and SHALL NOT link to a source code repository.

#### Scenario: Looking for source code
- **WHEN** a visitor looks through the header, the mobile menu, every section and the footer
- **THEN** they find no link to GitHub and no mention of an open-source edition or self-hosting

### Requirement: Outbound links open for everyone
Every external link on the landing page SHALL lead to a page that the public can open.

#### Scenario: Documentation link
- **WHEN** a visitor who is not signed in anywhere opens a documentation link
- **THEN** the documentation page loads

### Requirement: Unknown addresses
The landing site SHALL answer an address that has no page with status 404 and a page that leads back to the home page.

#### Scenario: Mistyped address
- **WHEN** a visitor opens `/pricng`
- **THEN** they see that the page does not exist and a link to the home page, and the status is 404

### Requirement: One address
The landing site SHALL be served at the environment's main domain. Where a `www.` address exists, it SHALL redirect permanently to the same page at the main domain, keeping the query.

#### Scenario: Campaign link with www
- **WHEN** a visitor opens `https://www.shortas.com/?utm_source=news`
- **THEN** they are sent to `https://shortas.com/?utm_source=news`

#### Scenario: Asked once
- **GIVEN** a visitor who made a cookie choice at the main domain
- **WHEN** they later open the `www.` address
- **THEN** they are not asked again

### Requirement: Documentation links lead to the customer guide
Every documentation link on the landing page SHALL lead to the customer guide of the same environment. An environment that has no guide configured SHALL show no documentation links.

#### Scenario: Guide of the same environment
- **WHEN** a visitor of the `dev` landing page chooses "Docs"
- **THEN** the guide at `dev`'s own `docs` address opens

#### Scenario: No guide configured
- **WHEN** the landing page runs without a configured guide address
- **THEN** the header, the sections and the footer show no documentation link

### Requirement: Way in for existing customers
The header SHALL offer "Log in", less prominent than "Start free", and SHALL lead to the configured dashboard. On phone-width screens it SHALL be in the mobile menu.

#### Scenario: Existing customer
- **WHEN** a customer without a session clicks "Log in"
- **THEN** the sign-in form appears without another click, and the dashboard opens once they have signed in

#### Scenario: Existing customer with a session
- **WHEN** a customer who is signed in to the dashboard clicks "Log in"
- **THEN** the dashboard opens

#### Scenario: Log in on a phone
- **WHEN** a visitor opens the mobile menu on a 360px wide screen
- **THEN** it offers "Log in", and "Start free" stays visible in the header

### Requirement: Colours of the hero example are named
The hero's example SHALL have a legend that names the colour of clicks and the colour of revenue. The legend SHALL be visible on wide and phone-width screens.

#### Scenario: First look at the example
- **WHEN** a visitor looks at the bars in the hero's example
- **THEN** a legend in the same frame says which colour is clicks and which is revenue

#### Scenario: Legend on a phone
- **WHEN** a visitor looks at the hero's example on a 360px wide screen
- **THEN** the legend is visible and nothing in the example is cut off

### Requirement: Accents are decoration
Petrol and lime accents on the landing page SHALL NOT be the only sign of anything a visitor needs to know. Decorative marks and lines SHALL be hidden from screen readers.

#### Scenario: Paid feature
- **WHEN** a visitor who cannot tell colours apart reaches a section about a paid feature
- **THEN** its label says in words which plans include it

#### Scenario: Screen reader in the hero
- **WHEN** a screen reader reads the hero
- **THEN** it announces the audience, the heading and the example without the decorative marks

### Requirement: Closing section stands out
The closing section SHALL differ from the sections around it by a dark background, and its "Start free" button SHALL be the most prominent thing in it.

#### Scenario: End of the page
- **WHEN** a visitor reaches the closing section
- **THEN** "Start free" stands out from "Contact sales" beside it

#### Scenario: Keyboard focus on the dark background
- **WHEN** a visitor moves to a button of the closing section with the keyboard
- **THEN** the focus indicator has a contrast of at least 3:1 against the dark background
