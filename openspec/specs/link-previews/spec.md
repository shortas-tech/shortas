# link-previews Specification

## Purpose

Lets a route owner choose how a short link looks when it is shared in chat and social apps, by serving their own title, description and image to link-preview crawlers while people are still redirected.

## Requirements

### Requirement: Preview fields on a route
A route SHALL have a preview title, a preview description and a preview image URL, each optional when the route is saved with OpenGraph off. They SHALL be kept when OpenGraph is turned off, so turning it back on restores them.

#### Scenario: Fields kept while switched off
- **GIVEN** a route with OpenGraph on and a preview title
- **WHEN** the owner turns OpenGraph off, saves, then turns it on again
- **THEN** the form shows the earlier preview title, description and image URL

### Requirement: Preview fields shown with the switch
The route form SHALL show the preview title, description and image URL fields only while "Enable OpenGraph" is on.

#### Scenario: Switch turned on
- **WHEN** the user turns "Enable OpenGraph" on in the route form
- **THEN** the preview title, description and image URL fields appear

#### Scenario: Switch turned off
- **WHEN** the user turns "Enable OpenGraph" off
- **THEN** the preview fields are hidden

### Requirement: Title required while OpenGraph is on
The system SHALL refuse to save a route that has OpenGraph on and no preview title, or a title made only of spaces. The dashboard SHALL show the problem at the title field before sending, and the API SHALL reject such a route on its own.

#### Scenario: Saving without a title in the dashboard
- **GIVEN** OpenGraph is on and the preview title is empty
- **WHEN** the user saves the route
- **THEN** the route is not saved and the title field says a title is required

#### Scenario: API request without a title
- **WHEN** a client creates or updates a route through the API with OpenGraph on and no preview title
- **THEN** the request is rejected with a validation error naming the preview title

#### Scenario: Optional description and image
- **WHEN** a route is saved with OpenGraph on, a preview title, and no description or image URL
- **THEN** the route is saved

### Requirement: Preview field limits
The preview title SHALL be at most 200 characters and the description at most 500. The preview image URL, when given, SHALL be an absolute `https` address of at most 2048 characters. The system SHALL refuse to save a route that breaks any of these limits.

#### Scenario: Image URL without https
- **WHEN** a route is saved with the preview image URL `http://example.com/card.png`
- **THEN** the route is not saved and the error names the preview image URL

#### Scenario: Title too long
- **WHEN** a route is saved with a 201-character preview title
- **THEN** the route is not saved and the error names the preview title

### Requirement: Link-preview crawlers get the preview page
When a known link-preview crawler requests an active route with OpenGraph on, the system SHALL answer with an HTML page instead of a redirect. The page SHALL carry Open Graph and Twitter card tags for the preview title, the description and image when set, and the short link's own address as its URL.

#### Scenario: Slack unfurls a link
- **GIVEN** an active route with OpenGraph on, a preview title, description and image URL
- **WHEN** Slack's link expander requests the short link
- **THEN** it receives a 200 HTML page whose `og:title`, `og:description`, `og:image` and matching `twitter:` tags carry those values, and whose `og:url` is the short link

#### Scenario: No image set
- **GIVEN** a route with OpenGraph on and no preview image URL
- **WHEN** a link-preview crawler requests it
- **THEN** the page has no `og:image` or `twitter:image` tag

#### Scenario: Crawler that does not look like a bot
- **GIVEN** an active route with OpenGraph on
- **WHEN** WhatsApp's link preview fetcher requests it
- **THEN** it receives the preview page

### Requirement: Everyone else is redirected
The system SHALL redirect every request that is not from a known link-preview crawler exactly as it would without OpenGraph, and SHALL redirect crawlers too when OpenGraph is off.

#### Scenario: Person opens the link
- **GIVEN** a route with OpenGraph on
- **WHEN** a person opens the short link in a browser
- **THEN** they are redirected to the destination as before

#### Scenario: OpenGraph off
- **GIVEN** a route with OpenGraph off
- **WHEN** a link-preview crawler requests it
- **THEN** it is redirected to the destination

### Requirement: No preview page for routes that do not redirect
A route that would not redirect a person, because it is blocked, suspended by its owner's plan, inactive or not found, SHALL NOT serve the preview page. A crawler SHALL get the same response a person would.

#### Scenario: Blocked route
- **GIVEN** a route with OpenGraph on that has been blocked as unsafe
- **WHEN** a link-preview crawler requests it
- **THEN** it gets the blocked response, with none of the route's preview tags

### Requirement: Preview values are shown as text
Preview values SHALL appear in the page only as escaped text, so that no value can add markup, tags or scripts to the page.

#### Scenario: Title with markup
- **GIVEN** a route whose preview title is `"><script>alert(1)</script>`
- **WHEN** a link-preview crawler requests it
- **THEN** the page's `og:title` holds that text literally and the page contains no script element

### Requirement: Preview fetches are not clicks
The system SHALL NOT record a request answered with the preview page as a click, so it does not appear in click counts or analytics, human or bot.

#### Scenario: Link shared in a group chat
- **GIVEN** a route with OpenGraph on
- **WHEN** a link-preview crawler fetches the short link and gets the preview page
- **THEN** the route's click counts do not change

### Requirement: Preview edits reach crawlers
A change to a route's preview fields SHALL be served to crawlers within a few minutes of being saved. The preview page SHALL tell caches to keep it for no more than 5 minutes.

#### Scenario: Title edited
- **GIVEN** a route with OpenGraph on
- **WHEN** the owner changes the preview title and a crawler fetches the link 5 minutes later
- **THEN** the crawler receives the new title

### Requirement: Available on every plan
Setting a link preview SHALL be allowed on every plan and SHALL NOT need any entitlement.

#### Scenario: Free plan
- **GIVEN** a user on the Free plan
- **WHEN** they turn on OpenGraph and save a route with a preview title
- **THEN** the route is saved and its preview is served to crawlers
