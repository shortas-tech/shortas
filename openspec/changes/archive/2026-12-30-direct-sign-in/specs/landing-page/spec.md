# Spec Delta

## MODIFIED Requirements

### Requirement: Main calls to action
The primary call to action in the header, hero and closing section SHALL be "Start free". It and the Free plan's button SHALL lead to the register form of the configured dashboard, or into the dashboard when the visitor has a session. The hero SHALL also link to pricing, and the closing section SHALL also offer to contact sales at the configured address.

#### Scenario: Start free
- **WHEN** a visitor without a session clicks "Start free" in the header, hero or closing section
- **THEN** the register form appears without another click

#### Scenario: Free plan
- **WHEN** a visitor without a session clicks "Get started" on the Free plan
- **THEN** the register form appears without another click

#### Scenario: Start free with a session
- **WHEN** a visitor who is signed in to the dashboard clicks "Start free"
- **THEN** the dashboard opens

#### Scenario: Hero's second action
- **WHEN** a visitor clicks the hero's second call to action
- **THEN** the page scrolls to pricing

#### Scenario: Closing contact
- **WHEN** a visitor clicks "Contact sales" in the closing section
- **THEN** their email client opens a new message to the configured sales address

#### Scenario: Phone-width screen
- **WHEN** a visitor opens the page on a phone-width screen
- **THEN** "Start free" is visible without opening the menu

## ADDED Requirements

### Requirement: Way in for existing customers
The header SHALL offer "Log in", less prominent than "Start free", and SHALL lead to the configured dashboard. On phone-width screens it SHALL be in the mobile menu.

#### Scenario: Existing customer
- **WHEN** a customer without a session clicks "Log in"
- **THEN** the sign-in form appears without another click, and the dashboard opens once they have signed in

#### Scenario: Existing customer with a session
- **WHEN** a customer who is signed in to the dashboard clicks "Log in"
- **THEN** the dashboard opens

#### Scenario: Log in on a phone
- **WHEN** a visitor opens the mobile menu on a 360px wide screen
- **THEN** it offers "Log in", and "Start free" stays visible in the header
