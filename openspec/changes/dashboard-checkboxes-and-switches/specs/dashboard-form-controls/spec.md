# Spec Delta

## ADDED Requirements

### Requirement: Checkboxes and radios share one look
Every checkbox and radio on a dashboard page or in a dashboard dialog SHALL have the same size, border, corner radius and checked colour as every other one of its kind, taken from the current theme in both light and dark mode. Checked, unchecked, disabled and keyboard-focused states SHALL each look distinct, and a keyboard-focused control SHALL show a visible focus ring.

#### Scenario: Same look across pages
- **WHEN** the route card selection checkbox, the conversion route picker checkboxes and the initialization wizard's skip-domain checkbox are shown at the same viewport width
- **THEN** their boxes have the same size, border, corner radius and checked colour

#### Scenario: Dark mode
- **GIVEN** the dashboard uses the dark theme
- **WHEN** an unchecked checkbox is shown
- **THEN** its box uses the dark theme's surface and border colours, not a white native box

#### Scenario: Keyboard focus
- **WHEN** the user moves focus to a checkbox or radio with the keyboard
- **THEN** a focus ring is visible around it

#### Scenario: Disabled checkbox
- **GIVEN** a route without an id is shown in the route list
- **WHEN** its card is shown
- **THEN** its selection checkbox looks disabled and cannot be ticked

### Requirement: On/off settings are switches
A dashboard form control that turns a saved setting on or off SHALL be shown as a switch, not a checkbox: Enable OpenGraph, Allow Debug and Exclude from conversion tracking in the route form, and Accept values only from servers in the conversion editor. Assistive technology SHALL announce each one as a switch with its on or off state.

#### Scenario: Route form options
- **WHEN** the user opens the route create or edit form
- **THEN** Enable OpenGraph, Allow Debug and Exclude from conversion tracking are each shown as a switch

#### Scenario: Toggle a switch
- **GIVEN** Allow Debug is off
- **WHEN** the user activates its switch with a tap, a click or the Space key
- **THEN** the switch shows on, and saving the route saves Allow Debug as enabled

#### Scenario: Announced as a switch
- **WHEN** assistive technology reads the Accept values only from servers control
- **THEN** it reports a switch with that label and its current on or off state

#### Scenario: Disabled switch
- **GIVEN** the route has no workspace
- **WHEN** the route form is shown
- **THEN** the Exclude from conversion tracking switch looks disabled and cannot be turned on

### Requirement: Switch rows
Each switch SHALL be shown in a row spanning the width of its form section, with its label at the start, the switch at the end, and any helper text below the label. Activating anywhere on the row's label or switch SHALL toggle it.

#### Scenario: Tap the label
- **GIVEN** Enable OpenGraph is off
- **WHEN** the user taps the words "Enable OpenGraph"
- **THEN** the switch turns on

#### Scenario: Narrow viewport
- **GIVEN** a viewport 360px wide
- **WHEN** the route form is shown
- **THEN** each option's switch sits at the end of its own row, and no row overflows the form horizontally

### Requirement: Touch targets for choice controls
On a device whose primary pointer is coarse, every checkbox, radio and switch on a dashboard page SHALL have a tap target, its own hit area together with its label's, at least 44px tall. This SHALL include each row of the conversion route picker.

#### Scenario: Conversion route picker on a phone
- **GIVEN** a touch device
- **WHEN** the conversion editor shows the route picker
- **THEN** each route row is at least 44px tall, and tapping anywhere on the row ticks or unticks that route

#### Scenario: Pointer devices
- **GIVEN** a device whose primary pointer is fine, such as a mouse
- **WHEN** the same picker is shown
- **THEN** its rows are not required to be 44px tall
