# Spec Delta

## MODIFIED Requirements

### Requirement: Devices chart groups by device type
The Dashboard's Devices chart SHALL be a bar list with one row per device type, largest first. Each row SHALL hold the clicks of every device model and operating system of that type, and SHALL show its device type's icon and label.

#### Scenario: Models of one type are added up
- **WHEN** the period's clicks come from iPhones on iOS and from Pixels on Android, and from Macs
- **THEN** the chart shows a Mobile row with the iPhone and Pixel clicks together, and a Desktop row with the Mac clicks

#### Scenario: Legend icons
- **WHEN** the Devices chart shows a Tablet row
- **THEN** that row shows the tablet icon and the label "Tablet"
