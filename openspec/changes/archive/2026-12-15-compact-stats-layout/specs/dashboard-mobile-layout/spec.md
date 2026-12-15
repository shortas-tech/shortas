# Spec Delta

## MODIFIED Requirements

### Requirement: Dashboard charts legible on narrow viewports
Dashboard charts SHALL fit within their cards at viewport widths down to 360px, with labels and legends not clipped.

#### Scenario: Distribution charts on a phone
- **GIVEN** a viewport 360px wide
- **WHEN** the Devices, Browsers and Traffic Sources cards render
- **THEN** each list's icons, names, bars and figures are fully visible inside its card

#### Scenario: Dashboard header controls on a phone
- **GIVEN** a viewport 360px wide
- **WHEN** the Dashboard page loads
- **THEN** the page header, period controls, stat tiles and any Needs Attention strip are fully visible without overlapping or overflowing
