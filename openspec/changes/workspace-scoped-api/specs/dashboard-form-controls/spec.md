# dashboard-form-controls Specification

## MODIFIED Requirements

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
- **WHEN** the route form is being saved
- **THEN** the Exclude from conversion tracking switch looks disabled and cannot be changed
