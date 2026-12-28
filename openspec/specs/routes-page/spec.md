# routes-page Specification

## Purpose

Defines how the dashboard's Routes page lists a workspace's routes and lets users find, compare and open them: the route cards and their list and grid layouts, search, filters, sort and pagination, the rail beside route detail views, and the route analytics header.

## Requirements

### Requirement: Route cards
At `/routes`, the Routes page SHALL show the current workspace's routes using the full width of the content area, each as one entry, called its card: a ruled row in the List layout and a ruled cell in the Grid layout. Each card SHALL show a selection checkbox, the route's favicon (or a link icon when it has none), its link, its status, its short URL, its destination, its click count and an actions menu button. Selecting a card outside its checkbox and actions menu SHALL open that route's analytics view on its own, without the route rail.

#### Scenario: Cards on desktop
- **GIVEN** a viewport wider than 900px and a workspace with routes
- **WHEN** the user opens `/routes`
- **THEN** route cards fill the content width, each showing a checkbox, link, status, short URL, destination and clicks, and no other route list is shown beside them

#### Scenario: Open a route
- **GIVEN** the route cards are shown
- **WHEN** the user selects the card for route `my-link`
- **THEN** the URL becomes `/routes/<id of my-link>`, its analytics are shown, and no route rail is shown

### Requirement: Route list layouts
The Routes toolbar SHALL offer two layouts for the route cards: List, with one card per row, and Grid, with as many columns of cards as fit the content width. List SHALL be the default. The chosen layout SHALL be remembered on the device and used the next time the page opens. Both layouts SHALL show the same routes, in the same order, with the same pagination.

#### Scenario: Switch to the grid
- **GIVEN** a viewport 1440px wide showing the List layout
- **WHEN** the user selects Grid
- **THEN** the same routes are shown as cards in several columns

#### Scenario: Layout remembered
- **GIVEN** the user selected Grid
- **WHEN** the user opens `/routes` again later on the same device
- **THEN** the routes are shown in the Grid layout

### Requirement: Long values truncated on route cards
A route card's link, short URL and destination SHALL each stay on a single line. A value too long for the card SHALL be cut short with an ellipsis, and its full value SHALL be shown on hover.

#### Scenario: Long destination
- **GIVEN** a route whose destination is 300 characters long
- **WHEN** the route cards render
- **THEN** the card is as tall as a card with a short destination, the destination ends in an ellipsis, and hovering it shows the full URL

### Requirement: Route list pagination
The route list SHALL load routes from the server one page of 50 at a time. It SHALL show the range shown and the total number of matching routes, and SHALL let the user move between pages. Every route in the workspace SHALL be reachable through pagination.

#### Scenario: Workspace with more routes than one page
- **GIVEN** a workspace with 142 routes
- **WHEN** the user opens `/routes`
- **THEN** the list shows 50 routes and "1–50 of 142", and the user can go to pages 2 and 3

#### Scenario: Last page
- **GIVEN** a workspace with 142 routes
- **WHEN** the user goes to page 3
- **THEN** the list shows routes 101–142

### Requirement: Route count above the list
The heading above the route cards SHALL show the total number of routes matching the current search and filter.

#### Scenario: Filtered count
- **GIVEN** a workspace with 142 routes of which 3 are blocked
- **WHEN** the user filters by "Blocked"
- **THEN** the heading shows a count of 3

### Requirement: Route search
The Routes toolbar SHALL offer a search field that matches routes whose link or destination contains the entered text, ignoring case, across all of the workspace's routes. Search results SHALL be paginated like the unfiltered list.

#### Scenario: Search by destination
- **GIVEN** a route whose destination contains `shop.example.com`
- **WHEN** the user types `SHOP.example`
- **THEN** that route is listed, and routes matching neither link nor destination are not

#### Scenario: Search resets the page
- **GIVEN** the user is on page 3 of the list
- **WHEN** the user changes the search text
- **THEN** the list shows the first page of results

### Requirement: Route status filter
The Routes toolbar SHALL offer a status filter with the options All, Active, Inactive and Blocked. "Blocked" SHALL match every blocked route, whatever the reason it was blocked. The filter SHALL apply across all of the workspace's routes, not only the page shown.

#### Scenario: Filter blocked routes
- **GIVEN** a workspace with blocked routes on several pages
- **WHEN** the user selects "Blocked"
- **THEN** the list shows only blocked routes, starting from the first page

### Requirement: Route list sort
The Routes toolbar SHALL offer the sort orders Newest (the default), Oldest and Link A–Z, applied across all matching routes before pagination. The list SHALL NOT offer sorting by clicks.

#### Scenario: Default order
- **WHEN** the user opens `/routes`
- **THEN** the most recently created route is first

#### Scenario: Sort by link
- **GIVEN** routes `beta`, `alpha` and `gamma` spread across pages
- **WHEN** the user selects "Link A–Z"
- **THEN** `alpha` is the first route on page 1

### Requirement: Click counts on route cards
Each route card SHALL show the route's total clicks over a period chosen in the Routes toolbar: 7 days (the default), 30 days or 90 days. A route with no recorded clicks in that period SHALL show 0. While analytics are paused for the workspace, the cards SHALL NOT show click counts and the toolbar SHALL NOT offer the period.

#### Scenario: Change the period
- **GIVEN** the cards show clicks for 7 days
- **WHEN** the user selects 30 days
- **THEN** each card shows its route's clicks over the last 30 days

#### Scenario: Route without clicks
- **GIVEN** a route that received no clicks in the chosen period
- **WHEN** the route cards render
- **THEN** its card shows 0 clicks

### Requirement: Route actions menu
Each route card SHALL have an actions menu button, always visible, that opens the actions allowed for that route: Copy URL and QR Code always; Edit, Move and Delete unless the workspace is read-only, with Move only when there is another workspace the route can be moved to; and, for the Owner, Swap for a route suspended by the plan. The menu SHALL NOT offer Unblock; a blocked route's card SHALL instead say that only an administrator can lift the block. Opening the menu SHALL NOT open the route.

#### Scenario: Actions on an active route
- **GIVEN** a workspace that is not read-only, an active route, and a second workspace of the same Owner in which the user is Owner or Admin
- **WHEN** the user opens that card's actions menu
- **THEN** it offers Copy URL, QR Code, Edit, Move and Delete, and the URL stays `/routes`

#### Scenario: Read-only workspace
- **GIVEN** a workspace suspended by the Owner's plan
- **WHEN** the user opens a card's actions menu
- **THEN** it offers Copy URL and QR Code only

#### Scenario: Actions on a blocked route
- **GIVEN** a workspace that is not read-only and a route blocked by a safety check
- **WHEN** the Owner opens that card's actions menu
- **THEN** it offers Copy URL, QR Code, Edit and Delete, and Move if there is a workspace to move to, and no Unblock, and the card says only an administrator can lift the block

#### Scenario: Nowhere to move to
- **GIVEN** the Owner's only workspace
- **WHEN** they open a card's actions menu
- **THEN** it doesn't offer Move

### Requirement: Create route from the page header
The Routes page header SHALL include a New route button that opens `/routes/new`. When the Owner's plan allows no more routes, the button SHALL be disabled and the page SHALL explain the limit. When the workspace is read-only, the button SHALL NOT be offered.

#### Scenario: Create a route
- **GIVEN** the plan allows more routes
- **WHEN** the user selects New route
- **THEN** the URL becomes `/routes/new`

#### Scenario: Route limit reached
- **GIVEN** the Owner's plan allows no more routes
- **WHEN** the user opens `/routes`
- **THEN** the New route button is disabled and an upgrade hint names the limit

### Requirement: Route rail beside detail views
Above 900px, the Routes page SHALL show a narrow rail of routes beside the content only while comparing routes. A Routes view that is not part of a comparison SHALL NOT show the rail. Each rail entry SHALL show the route's link and a status indicator, and the current route SHALL be highlighted. Selecting an entry SHALL open that route's analytics and keep the comparison. The rail SHALL include a control that returns to `/routes`. While the page scrolls, the rail SHALL stay in view below the top bar.

#### Scenario: Move between routes
- **GIVEN** a viewport wider than 900px comparing `alpha` and `beta`, showing `alpha`
- **WHEN** the user selects `beta` in the rail
- **THEN** `beta`'s analytics are shown, `beta` is highlighted in the rail, and the rail still lists `alpha` and `beta`

#### Scenario: Rail stays in view while scrolling
- **GIVEN** a viewport wider than 900px comparing `alpha` and `beta`
- **WHEN** the user scrolls down `alpha`'s analytics
- **THEN** the rail stays in view below the top bar and its entries can still be selected

#### Scenario: Single route has no rail
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens `/routes/<id of alpha>` without a comparison
- **THEN** `alpha`'s analytics are shown and no route rail is shown

#### Scenario: Back to the list
- **GIVEN** the rail is shown
- **WHEN** the user selects the control to return to all routes
- **THEN** the URL becomes `/routes`, the route cards are shown, and the compared routes are still selected

### Requirement: Rail inactive while editing
While a route form or the QR designer is shown during a comparison, the rail SHALL be visibly dimmed and SHALL NOT respond to selection. A route form or QR designer opened outside a comparison SHALL be shown without the rail.

#### Scenario: Editing a route
- **GIVEN** a viewport wider than 900px comparing `alpha` and `beta`
- **WHEN** the user opens Edit for `alpha`
- **THEN** the rail is dimmed and selecting a rail entry does nothing

#### Scenario: Editing outside a comparison
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens `/routes/<id>/edit` without a comparison
- **THEN** the form is shown and no route rail is shown

### Requirement: Destination shown on one line in the analytics header
The route analytics header SHALL show the route's destination on a single line, cut short with an ellipsis when it does not fit, with the full URL shown on hover. The header SHALL offer a control that copies the full destination and a control that opens it in a new browser tab. A long destination SHALL NOT change the header's height.

#### Scenario: Long destination
- **GIVEN** a route whose destination is 300 characters long
- **WHEN** the user opens `/routes/<id>`
- **THEN** the header shows the destination on one line ending in an ellipsis, and the stat tiles start at the same position as for a route with a short destination

#### Scenario: Copy the destination
- **GIVEN** the user is on `/routes/<id>`
- **WHEN** the user selects the copy-destination control
- **THEN** the full destination URL is copied to the clipboard and the control confirms it

### Requirement: Select routes on the route cards
Ticking a route card's checkbox SHALL select that route without opening it, and unticking it SHALL deselect it. The selection SHALL be kept while the user changes page, search, filter, sort or layout, and while the user visits other Routes views. Changing workspace SHALL clear it.

#### Scenario: Tick a card
- **GIVEN** the route cards are shown
- **WHEN** the user ticks the checkbox on `alpha`'s card
- **THEN** `alpha` is selected and the URL stays `/routes`

#### Scenario: Selection across pages
- **GIVEN** `alpha` on page 1 is selected
- **WHEN** the user goes to page 2 and ticks `beta`
- **THEN** both `alpha` and `beta` are selected, and `alpha`'s checkbox is ticked on returning to page 1

#### Scenario: Workspace change clears the selection
- **GIVEN** routes are selected
- **WHEN** the user switches to another workspace
- **THEN** no routes are selected

### Requirement: Selection bar
While at least one route is selected, the route list SHALL show the number of selected routes and a control that clears the selection. While two or more routes are selected, it SHALL also show a Compare button. With fewer than two selected, no Compare button SHALL be shown.

#### Scenario: One route selected
- **GIVEN** no routes are selected
- **WHEN** the user ticks `alpha`
- **THEN** the list shows "1 selected" and a clear control, and no Compare button

#### Scenario: Two routes selected
- **GIVEN** `alpha` is selected
- **WHEN** the user ticks `beta`
- **THEN** the list shows "2 selected" and a Compare button

#### Scenario: Clear the selection
- **GIVEN** three routes are selected
- **WHEN** the user selects the clear control
- **THEN** no routes are selected and the selection bar is hidden

### Requirement: Compare selected routes
Selecting Compare SHALL open the analytics of the first selected route with the rail listing exactly the selected routes, in the order they were selected, and no others. The comparison SHALL be addressed by the URL, so that opening the same URL again restores it, including routes that are not on the list's current page.

#### Scenario: Start a comparison
- **GIVEN** `beta`, `alpha` and `gamma` were selected in that order
- **WHEN** the user selects Compare
- **THEN** `beta`'s analytics are shown and the rail lists `beta`, `alpha`, `gamma` and no other route

#### Scenario: Reopen a comparison link
- **GIVEN** the URL of a comparison of `alpha` and `beta`, where `beta` is not on the list's first page
- **WHEN** the user opens it in a new tab
- **THEN** the analytics of the route in the URL are shown and the rail lists `alpha` and `beta`

### Requirement: Comparison rail lists only the compared routes
The rail shown during a comparison SHALL NOT offer a search field or a control to load more routes. The list's search, filter and sort SHALL NOT change which routes it lists.

#### Scenario: List filter does not affect the comparison
- **GIVEN** the list is filtered to "Blocked" and the user compares two active routes
- **WHEN** the comparison opens
- **THEN** the rail lists both active routes and offers no search field or "Load more"

### Requirement: Switching compared routes keeps the analytics in place
When the user moves to another route from the rail, the analytics view SHALL keep its scroll position and chosen period, and SHALL keep showing the previous route's figures, visibly marked as updating, until the new route's figures arrive. Figures that arrive for a route the user has already left SHALL NOT be shown.

#### Scenario: Switch while scrolled down
- **GIVEN** a comparison of `alpha` and `beta`, scrolled down to `alpha`'s charts with the 30 days period chosen
- **WHEN** the user selects `beta` in the rail
- **THEN** the view stays at the same scroll position with the 30 days period, shows `alpha`'s figures as updating, and then shows `beta`'s figures there

#### Scenario: Slow answer for the route left behind
- **GIVEN** a comparison of `alpha` and `beta` where `alpha`'s figures are still loading
- **WHEN** the user selects `beta` and `beta`'s figures arrive before `alpha`'s
- **THEN** `beta`'s figures stay shown when `alpha`'s arrive

### Requirement: Route views scroll as one page
On Routes views other than the list, the whole page SHALL scroll, not a pane inside it. The app footer SHALL follow the end of the route's content, spanning the content area's full width including below the rail, and SHALL NOT stay fixed over the content.

#### Scenario: Footer after the analytics
- **GIVEN** a viewport wider than 900px comparing `alpha` and `beta`
- **WHEN** the user scrolls to the end of `alpha`'s analytics
- **THEN** the footer appears once, after the analytics, across the full width of the content area

#### Scenario: Footer on a single route
- **GIVEN** the user opens `/routes/<id of alpha>` without a comparison
- **WHEN** the user scrolls to the end of the analytics
- **THEN** the footer appears once, after the analytics

### Requirement: Route analytics spacing matches the Dashboard
In the route analytics view, the gap between the period selector and the rule above the key figures, and the gap below the last section, SHALL match the Dashboard page's spacing. No other divider SHALL be drawn between the header and the key figures.

#### Scenario: Header and stat cards
- **GIVEN** a viewport wider than 900px
- **WHEN** the user opens a route's analytics
- **THEN** one rule is shown between the header and the key figures, and its distance from the period selector equals the Dashboard's

### Requirement: Each country and browser listed once
The route analytics' top countries and browser breakdown, and the Dashboard's, SHALL list each country and each browser once, with its clicks summed over every location and browser version reported for it. Moving between routes SHALL replace these lists, never add to them.

#### Scenario: Country reported for several locations
- **GIVEN** a route whose clicks from Germany are reported for two locations, 30 and 12 clicks
- **WHEN** the user opens its analytics
- **THEN** Germany is listed once in the top countries with 42 clicks

#### Scenario: Switching compared routes
- **GIVEN** a comparison of `alpha` and `beta`, showing `alpha`'s top countries
- **WHEN** the user selects `beta` and then `alpha` again
- **THEN** the top countries list shows only `alpha`'s countries, each once, as many as before

#### Scenario: Browser versions
- **GIVEN** clicks reported for Chrome 120 and Chrome 121
- **WHEN** the browser breakdown is shown
- **THEN** Chrome is listed once with the clicks of both versions

### Requirement: Card selection hit area
On a device whose primary pointer is coarse, a route card's selection checkbox SHALL have a hit area at least 44px wide and 44px tall around it, in both the List and Grid layouts. A tap anywhere in that area SHALL tick or untick the checkbox, and SHALL NOT open the route.

#### Scenario: Near miss selects
- **GIVEN** a touch device showing the route cards
- **WHEN** the user taps inside the selection area of `alpha`'s card, just outside the visible box
- **THEN** `alpha` is selected and the URL stays `/routes`

#### Scenario: Untick from the hit area
- **GIVEN** a touch device and `alpha` is selected
- **WHEN** the user taps inside the selection area of `alpha`'s card
- **THEN** `alpha` is deselected and the URL stays `/routes`

#### Scenario: Grid layout
- **GIVEN** a touch device and the Grid layout
- **WHEN** the route cards are shown
- **THEN** each card's selection area is at least 44px wide and 44px tall, and does not cover the card's link or actions menu button

#### Scenario: Outside the area still opens
- **GIVEN** a touch device showing the route cards
- **WHEN** the user taps `alpha`'s card outside its selection area and actions menu
- **THEN** `alpha`'s analytics view opens

### Requirement: Short address shown while creating a route
The create route form SHALL show the full short address the route will have, from the chosen domain and the typed link, and update it as either changes.

#### Scenario: Typing a link
- **GIVEN** the domain `go.northwind.example` is chosen
- **WHEN** the member types `spring-sale`
- **THEN** the form shows `go.northwind.example/spring-sale`

### Requirement: Fixed values shown as text when editing
The edit route form SHALL show the workspace, domain and short link as plain text rather than disabled fields, and SHALL say once that the domain and short link cannot be changed after creation and that the workspace is changed with Move.

#### Scenario: Edit a route
- **WHEN** a member opens `/routes/<id>/edit`
- **THEN** the workspace, domain and link are readable text, and the destination is an editable field

### Requirement: Closed form sections show their value
Redirect Options, Conditional Routes, and Tags & Options in the route form SHALL each open and close, and SHALL show a short summary of their current value while closed. A section with an invalid field SHALL open when the form is submitted.

#### Scenario: Route with conditions
- **WHEN** a member opens the form of a route with two conditions and closes Conditional Routes
- **THEN** its heading shows "2 conditions"

#### Scenario: Error in a closed section
- **GIVEN** Enable OpenGraph is on, its preview title is empty, and Tags & Options is closed
- **WHEN** the member submits the form
- **THEN** the section opens and shows the error at the preview title

### Requirement: QR preview stays in view
The QR designer SHALL keep the preview in view beside the settings while they scroll on wide viewports, and SHALL show it before the settings at 900px and below.

#### Scenario: Phone
- **WHEN** a member opens a route's QR designer on a 360px-wide viewport
- **THEN** the preview comes before the settings

### Requirement: QR size changes the result, not the preview
Changing the size in the QR designer SHALL NOT change the size, position or drawing of the preview. The chosen size SHALL be shown in pixels, and SHALL be the width and height of the downloaded and the saved file. That file SHALL otherwise look the same as the preview.

#### Scenario: Moving the slider
- **WHEN** a member moves the size from 120px to 512px
- **THEN** the shown size follows, and the code in the preview neither moves, resizes nor flickers

#### Scenario: Download
- **WHEN** the member chooses 400px and downloads the SVG
- **THEN** the file is 400 pixels wide and high, with the same margin in proportion as the preview

#### Scenario: Size saved
- **WHEN** the member saves at 400px and opens the designer again
- **THEN** the size shows 400px, and the saved image is 400 pixels wide and high

### Requirement: Saved QR logo shown again
Opening the QR designer of a route with a saved logo SHALL show the preview with that logo. A replaced logo SHALL be shown instead of the earlier one, whatever the browser has cached.

#### Scenario: Open again
- **GIVEN** a member added a logo and saved
- **WHEN** they leave the designer and open it again, at once or days later
- **THEN** the preview shows the code with the logo

#### Scenario: Logo replaced
- **GIVEN** a saved PNG logo
- **WHEN** a member saves another PNG as the logo and opens the designer again
- **THEN** the preview shows the new logo

### Requirement: QR logo file types
The QR designer SHALL accept a PNG, JPG, GIF, WebP or SVG image as the logo, and SHALL refuse any other file when it is chosen, with a message naming the accepted types.

#### Scenario: SVG logo
- **WHEN** a member saves an SVG logo and opens the designer again
- **THEN** the save is reported as successful and the preview shows the logo

#### Scenario: Other file
- **WHEN** a member chooses a text file or a BMP image
- **THEN** a message names the accepted types, and the preview does not change

### Requirement: Unusable QR logo does not blank the preview
When a logo cannot be loaded or read, the QR designer SHALL say so and SHALL draw the code without it. For a saved logo, Save SHALL be unavailable until the member chooses another image or removes the logo, so that the logo is not dropped unnoticed.

#### Scenario: Saved logo missing
- **WHEN** a member opens the designer of a route whose saved logo no longer exists
- **THEN** the preview shows the code without a logo, a message says the logo could not be loaded, and Save is unavailable

#### Scenario: Missing logo removed
- **WHEN** the member then removes the logo
- **THEN** the message goes away and Save is available

#### Scenario: Chosen file is not a readable image
- **WHEN** a member chooses a damaged image file
- **THEN** a message says it cannot be read, and the preview and the current logo stay as they were

### Requirement: Failed QR save is reported
The QR designer SHALL report a save as successful only when the logo, the image and the settings were all stored. When an upload is refused, it SHALL show an error and SHALL NOT change the saved settings.

#### Scenario: Logo upload refused
- **WHEN** a member saves a new logo and the storage refuses the upload
- **THEN** an error is shown, no success message appears, and the route's saved settings are unchanged

#### Scenario: Saving again
- **WHEN** the member then saves again and the upload is accepted
- **THEN** the logo is uploaded and the save is reported as successful

### Requirement: Move a route
Move SHALL open a dialog that lists the workspaces the route can be moved to. After moving, the route SHALL leave the list, and the dashboard SHALL say where it went. The current workspace SHALL stay selected.

#### Scenario: Move from the list
- **GIVEN** "Launch" is the current workspace
- **WHEN** the user moves the route `spring` to "Marketing"
- **THEN** a message says that `spring` is now in "Marketing", the list no longer shows it, and "Launch" is still selected

#### Scenario: Move refused
- **WHEN** the API refuses the move
- **THEN** the dialog stays open and shows the reason

### Requirement: Route that is not in the current workspace
Opening the address of a route that is not in the current workspace SHALL show that the route isn't in this workspace and may be in another one, and offer the way back to the list. It SHALL NOT show a blank page or another route.

#### Scenario: Address from a colleague
- **GIVEN** "Launch" is the current workspace and a route is in "Marketing"
- **WHEN** the user opens `/routes/<id>` of that route
- **THEN** the page says that the route isn't in "Launch" and to switch the workspace at the top if it is in another one

#### Scenario: Switch to the right workspace
- **GIVEN** that message is shown
- **WHEN** the user selects "Marketing"
- **THEN** the route is shown
