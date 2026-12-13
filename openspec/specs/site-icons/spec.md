# site-icons Specification

## Purpose

Defines the icons Shortas's own web apps (the landing page and the dashboard) give browsers and operating systems for tabs, bookmarks and home screens, so every Shortas tab is recognisably Shortas.

## Requirements

### Requirement: One Shortas icon across apps
The landing page and the dashboard SHALL show the same Shortas brand icon: a white lowercase "s" followed by an amber dot on a navy rounded tile. Neither app SHALL show a third-party placeholder icon, such as the Create React App logo, or no icon at all.

#### Scenario: Tabs side by side
- **GIVEN** a browser with the landing page open in one tab and the dashboard in another
- **WHEN** the user looks at the tab bar
- **THEN** both tabs show the same Shortas icon

#### Scenario: No placeholder
- **WHEN** a browser requests `/logo192.png` or `/logo512.png` from the landing page
- **THEN** it does not receive the Create React App logo

### Requirement: Browser tab icon
Each app's HTML SHALL declare a scalable SVG icon and a fallback ICO icon holding at least 16px and 32px images. Each app SHALL also serve that ICO at `/favicon.ico` for browsers and tools that request it without reading the page.

#### Scenario: Modern browser
- **WHEN** a browser that supports SVG icons loads either app
- **THEN** its tab shows the Shortas icon, drawn from the SVG

#### Scenario: Direct favicon request
- **WHEN** a client requests `/favicon.ico` from the dashboard
- **THEN** it receives an icon image with an image content type, not the dashboard's HTML page

### Requirement: Home-screen and installed-app icons
Each app SHALL declare a 180px Apple touch icon in its HTML. Each app's web app manifest SHALL list 192px and 512px PNG icons plus a separate 512px maskable icon, and SHALL use Shortas brand colours for its theme and background.

#### Scenario: Add to home screen on iOS
- **WHEN** a user adds the landing page or the dashboard to an iPhone home screen
- **THEN** the home-screen icon is the Shortas icon, not a screenshot of the page

#### Scenario: Install on Android
- **WHEN** a user installs the dashboard from an Android browser
- **THEN** the launcher shows the Shortas icon, filling the launcher's icon shape without being clipped

### Requirement: Icon updates reach returning visitors
The icon files SHALL be served with a cache lifetime of at most one day and without the `immutable` directive, so that a changed icon reaches returning visitors within a day of a deploy. Hashed build assets SHALL keep their long-lived caching.

#### Scenario: Icon headers
- **WHEN** a client requests `/favicon.svg` or `/favicon.ico` from either app
- **THEN** the response's cache lifetime is one day or less and it is not marked immutable

#### Scenario: Build assets unchanged
- **WHEN** a client requests a hashed JavaScript file under `/static/`
- **THEN** it is still cached for one year as immutable
