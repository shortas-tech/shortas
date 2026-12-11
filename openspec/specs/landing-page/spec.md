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
The landing page SHALL present its sections in this order: hero, conversion tracking, agencies, features, AI assistants, how it works, pricing, FAQ, open source, closing call to action, footer.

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
The landing page SHALL have a section for agencies reachable at `#agencies`. It SHALL explain that each client can have a separate workspace, that links can use the client's own domain, and that teammates and clients can be invited with roles.

#### Scenario: Separate clients
- **WHEN** an agency reads the section
- **THEN** they learn that each client's links and analytics can be kept in a separate workspace

### Requirement: Features section
The features section SHALL cover conditional routing, custom domains with automatic certificates, the QR code designer, click analytics and link checks. Each feature SHALL be described by what the customer can do with it.

#### Scenario: Conditional routing
- **WHEN** a visitor reads about conditional routing
- **THEN** they see that one link can lead to different pages by country, device or language, or by a percentage split

#### Scenario: QR codes
- **WHEN** a visitor reads about QR codes
- **THEN** they see that colors, dot style and a logo can be chosen

### Requirement: AI assistants section
The landing page SHALL have an AI assistants section reachable at `#ai`. It SHALL name supported assistants, link to the dashboard's AI assistants page and to the setup guide, and be marked as included in Pro.

#### Scenario: Connect an assistant
- **WHEN** a visitor chooses to connect an assistant
- **THEN** they go to the dashboard's AI assistants page

### Requirement: Steps describe the hosted service
The "How it works" section SHALL describe starting with hosted Shortas in three steps: add a domain, create a link, see results. It SHALL NOT ask the visitor to install or deploy anything.

#### Scenario: Getting started
- **WHEN** a visitor reads how it works
- **THEN** they see the three steps in order, and none involves deploying software

### Requirement: FAQ
The landing page SHALL have an FAQ reachable at `#faq`. It SHALL answer what happens when a subscription is cancelled, what happens above the monthly click limit and the other limits, whose plan applies in a shared workspace, how payment works, and whether Shortas can be self-hosted.

#### Scenario: Over the click limit
- **WHEN** a visitor reads what happens above the monthly click limit
- **THEN** they learn that links keep redirecting and clicks keep being recorded, and that analytics are paused until the next month or an upgrade

#### Scenario: Cancelling
- **WHEN** a visitor reads what happens when they cancel Pro
- **THEN** they learn that Pro lasts until the paid period ends, and that links, domains and workspaces above the Free limits are then suspended, not deleted

#### Scenario: Shared workspace
- **WHEN** a visitor reads whether invited people need to pay
- **THEN** they learn that the workspace owner's plan applies, except for AI assistants, which need Pro for each person who connects one

#### Scenario: Keyboard use
- **WHEN** a visitor moves through the FAQ with the keyboard only
- **THEN** they can reach, open and close every question

### Requirement: Open-source edition
The landing page SHALL have an open-source section reachable at `#open-source`, after pricing. It SHALL state that an open-source edition is MIT licensed and free to self-host, and that newer features are only in the hosted service. It SHALL link to the public source repository and the self-hosting guide.

#### Scenario: Differences are clear
- **WHEN** a visitor reads the open-source section
- **THEN** they learn that the open-source edition lacks newer features, such as AI assistants

#### Scenario: Visitor wants to self-host
- **WHEN** a visitor follows the section's links
- **THEN** they reach the public repository or the self-hosting guide

### Requirement: Main calls to action
The primary call to action in the header, hero and closing section SHALL be "Start free" and SHALL lead to the configured dashboard URL. The hero SHALL also link to pricing, and the closing section SHALL also offer to contact sales at the configured address.

#### Scenario: Start free
- **WHEN** a visitor clicks "Start free" in the header, hero or closing section
- **THEN** they go to the dashboard URL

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
The footer SHALL group links to the product sections, contact, documentation and the open-source project. It SHALL show the configured sales address.

#### Scenario: Contact from the footer
- **WHEN** a visitor looks for a contact in the footer
- **THEN** they find the sales address as a link that opens an email

### Requirement: Honest claims
The landing page SHALL only claim what the hosted service does today. It SHALL NOT show customer logos, testimonials or usage figures that are not real, promise an uptime, or claim legal compliance. Figures in illustrations SHALL be marked as examples. It SHALL NOT name the provider of link checks.

#### Scenario: Example figures
- **WHEN** a visitor sees clicks, conversions or revenue in an illustration
- **THEN** the illustration is marked as an example

#### Scenario: Link checks
- **WHEN** a visitor reads about link checks
- **THEN** they see that destinations are checked for known threats, without a provider's name

### Requirement: Pro features are marked outside pricing
Wherever the landing page promotes a feature that Free does not include, it SHALL say that the feature is part of Pro.

#### Scenario: Hero promises sales figures
- **WHEN** a visitor reads the hero's promise about sales
- **THEN** the hero says that conversion tracking is included in Pro

### Requirement: Search and sharing metadata
The page's title, description and social preview SHALL describe Shortas for marketing teams. Its canonical and social addresses SHALL be `https://shortas.com/`, and the social preview SHALL include an image that loads from an absolute address.

#### Scenario: Shared link
- **WHEN** someone shares the landing page in a chat or social network
- **THEN** the preview shows the title, the description and an image

#### Scenario: Canonical address
- **WHEN** a search engine reads the page
- **THEN** the canonical address is `https://shortas.com/`

### Requirement: Working outbound links
Every external link on the landing page SHALL lead to a page that the public can open.

#### Scenario: Source code link
- **WHEN** a visitor who is not signed in to GitHub opens a source code link
- **THEN** the repository page loads

### Requirement: Works on small screens
The landing page SHALL fit a 360px wide screen without horizontal page scrolling.

#### Scenario: Phone
- **WHEN** a visitor opens the page on a 360px wide screen
- **THEN** every section is readable without scrolling sideways
