# Spec Delta

## MODIFIED Requirements

### Requirement: Pages keep their look
Headings and large figures SHALL appear in Bricolage Grotesque, other text in DM Sans, and addresses and code in JetBrains Mono. Text SHALL stay readable while a font loads, and in scripts a typeface does not have.

#### Scenario: Slow connection
- **WHEN** a visitor opens a page and its font has not loaded yet
- **THEN** the text is shown in a system font

#### Scenario: Name in another script
- **WHEN** a user's name contains Cyrillic, Greek or Vietnamese letters
- **THEN** those letters appear in the same typeface as the rest, where the typeface has them, and in a system font otherwise
