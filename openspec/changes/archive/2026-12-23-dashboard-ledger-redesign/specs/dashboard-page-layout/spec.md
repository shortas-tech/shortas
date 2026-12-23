# Spec Delta

## ADDED Requirements

### Requirement: Footer links
The dashboard footer SHALL link to the Terms and the Privacy policy. It SHALL NOT link to GitHub.

#### Scenario: Footer
- **WHEN** a member scrolls to the end of any dashboard page
- **THEN** the footer shows the copyright line, Terms and Privacy, and no GitHub link

### Requirement: Forms use the narrow width
The route form and the conversion form SHALL limit their content column to 820px, aligned to the shared left edge.

#### Scenario: Create a route on a wide viewport
- **WHEN** a member opens `/routes/new` on a 1440px-wide viewport
- **THEN** the form is 820px wide and the spare space is to its right

## MODIFIED Requirements

### Requirement: Narrow-content pages share one width
The AI assistants and Settings pages SHALL limit their content column to the same maximum width of 820px, aligned to the shared left edge, and SHALL NOT center that column in the remaining space.

#### Scenario: Wide viewport
- **WHEN** the Settings page is shown on a viewport wide enough for a content column over 820px
- **THEN** its sections are 820px wide, match the AI assistants page's content width, and leave the extra space to their right

#### Scenario: Narrow viewport
- **WHEN** either page is shown on a viewport whose content area is narrower than 820px
- **THEN** the content column fills the available width with the same side padding as other pages, without horizontal scrolling
