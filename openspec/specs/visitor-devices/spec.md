# visitor-devices Specification

## Purpose

Turns the user-agent data recorded with each click into a device type (desktop, mobile, tablet, bot) and shows visitors' device types, browsers and operating systems on the dashboard with recognisable icons.

## Requirements

### Requirement: Clicks are classified by device type
The dashboard SHALL classify every click as desktop, mobile, tablet, bot or unknown, using only the data recorded with the click: operating system, browser, device model and bot flag. Bot SHALL take precedence over every other type. A click whose data fits no type SHALL be unknown.

#### Scenario: Bot flag wins
- **WHEN** a click is flagged as a bot, whatever its operating system
- **THEN** its device type is bot

#### Scenario: Crawler device model
- **WHEN** a click's device model is "Spider"
- **THEN** its device type is bot

#### Scenario: Phone
- **WHEN** a click comes from iOS on an iPhone, or from Android with a mobile browser such as "Chrome Mobile"
- **THEN** its device type is mobile

#### Scenario: Android browser without a mobile variant
- **WHEN** a click comes from Android with a browser whose name is the same on phones and tablets, such as "Samsung Internet" or an in-app browser like "Instagram"
- **THEN** its device type is mobile

#### Scenario: Tablet
- **WHEN** a click's device model is "iPad", or it comes from Android with the non-mobile variant of a browser that has one (such as "Chrome" rather than "Chrome Mobile")
- **THEN** its device type is tablet

#### Scenario: Android without browser information
- **WHEN** a click comes from Android, its device model is not "iPad", and its browser is not known
- **THEN** its device type is mobile

#### Scenario: Computer
- **WHEN** a click comes from Windows, Mac OS X, Linux, Ubuntu or Chrome OS
- **THEN** its device type is desktop

#### Scenario: Nothing recognisable
- **WHEN** a click's operating system is "Other" or was not recorded, and it is not a bot
- **THEN** its device type is unknown

### Requirement: Clickstream shows device type
Each Clickstream row's Device cell SHALL show an icon and a label for the click's device type. When the parser reported a specific device model, the cell SHALL show that model as a secondary line.

#### Scenario: Phone with model
- **WHEN** the Clickstream lists a click from an iPhone
- **THEN** its Device cell shows the mobile icon, the label "Mobile" and the secondary line "iPhone"

#### Scenario: No useful model
- **WHEN** the Clickstream lists a desktop click whose device model is "Other" or was not recorded
- **THEN** its Device cell shows the desktop icon and the label "Desktop", with no secondary line

#### Scenario: Unknown device type
- **WHEN** the Clickstream lists a click whose device type is unknown
- **THEN** its Device cell shows a generic icon and the label "Unknown"

### Requirement: Clickstream shows browser and OS icons
Each Clickstream row's Browser / OS cell SHALL show the browser's icon before its name and the operating system's icon before its name and version. A browser or operating system without its own icon SHALL get a generic browser or system icon. The names SHALL stay visible as text.

#### Scenario: Known browser and system
- **WHEN** the Clickstream lists a click from Chrome Mobile on Android 14
- **THEN** the cell shows the Chrome icon before "Chrome Mobile" and the Android icon before "Android 14"

#### Scenario: Browser variants share an icon
- **WHEN** the Clickstream lists clicks from "Safari" and from "Mobile Safari"
- **THEN** both show the Safari icon

#### Scenario: Unrecognised browser
- **WHEN** the Clickstream lists a click from a browser without its own icon, such as "Instagram"
- **THEN** the cell shows the generic browser icon before "Instagram"

### Requirement: Clickstream filters by device type
The Clickstream device filter SHALL offer All Devices, Desktop, Mobile, Tablet and Bot. Choosing a type SHALL list only the clicks of that device type.

#### Scenario: Filter to mobile
- **WHEN** the user chooses Mobile in the device filter
- **THEN** only clicks whose device type is mobile are listed

#### Scenario: Filter to bots
- **WHEN** the user chooses Bot in the device filter
- **THEN** only clicks whose device type is bot are listed

### Requirement: Devices chart groups by device type
The Dashboard's Devices chart SHALL have one slice per device type. Each slice SHALL hold the clicks of every device model and operating system of that type. Each legend entry SHALL show its device type's icon and label.

#### Scenario: Models of one type are added up
- **WHEN** the period's clicks come from iPhones on iOS and from Pixels on Android, and from Macs
- **THEN** the chart shows a Mobile slice with the iPhone and Pixel clicks together, and a Desktop slice with the Mac clicks

#### Scenario: Legend icons
- **WHEN** the Devices chart shows a Tablet slice
- **THEN** its legend entry shows the tablet icon and the label "Tablet"

### Requirement: Icons load nothing from third parties
The browser, operating system and device-type icons SHALL ship with the dashboard. Showing them SHALL NOT make requests to any other origin.

#### Scenario: Offline icons
- **WHEN** the Clickstream page renders rows with browser and system icons
- **THEN** no request is made to any origin other than the dashboard's own for those icons
