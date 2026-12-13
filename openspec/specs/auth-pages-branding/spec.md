# auth-pages-branding Specification

## Purpose

Defines how Shortas-branded Keycloak pages (the sign-in pages, the account console and the admin console) look and behave, so every identity screen a user or operator sees reads as part of Shortas.

## Requirements

### Requirement: Required-field marker sits beside its label
On every Keycloak sign-in page form, a required field's marker SHALL appear on the same line as that field's label, directly after the label text.

#### Scenario: Registration form markers
- **WHEN** a visitor opens the registration page
- **THEN** each required field's `*` marker appears on the same line as its label, not on a line of its own

#### Scenario: Long label at narrow width
- **WHEN** the registration page is viewed at a viewport width of 360px
- **THEN** each marker still follows its label text and never starts a line by itself

### Requirement: First empty field receives focus
On page load, every Keycloak sign-in page that shows text inputs SHALL focus the first visible, enabled, empty text input in document order. If every input is filled, it SHALL focus none.

#### Scenario: Registration focuses first name
- **WHEN** a visitor opens the registration page, whose first field is First name
- **THEN** the First name input has focus

#### Scenario: Login with remembered username
- **WHEN** the login page opens with the email already filled in
- **THEN** the password input has focus

#### Scenario: Error re-render keeps entered values
- **WHEN** the registration page is shown again after a validation error, with first name, last name and email filled in and the password empty
- **THEN** the password input has focus

### Requirement: Every sign-in page carries Shortas branding
Every page Keycloak renders through the Shortas login theme SHALL show the Shortas branding panel and card, and its form content SHALL use Shortas fonts, colours, inputs and buttons. This includes registration, forgot password, update password, configure OTP, OTP verification, required-action, info and error pages.

#### Scenario: Password change from the dashboard
- **WHEN** a user chooses Change Password in dashboard Settings and continues to Keycloak's update-password page
- **THEN** the page shows the Shortas branding, and its password inputs and submit button match the login page's inputs and button

#### Scenario: Two-factor setup
- **WHEN** a user sets up an authenticator app
- **THEN** the configure-OTP page shows the Shortas branding, with the setup steps, QR code, authenticator app list, one-time code input and device name input styled to match the rest of the theme

#### Scenario: Two-factor verification
- **WHEN** a user with an authenticator app configured signs in
- **THEN** the one-time code page shows the Shortas branding with a styled code input and submit button

### Requirement: Sign-in page submit feedback
On every Shortas sign-in page form, the submit button SHALL show a busy state and SHALL be disabled after the form is submitted, so it cannot be submitted twice.

#### Scenario: Submitting registration
- **WHEN** a visitor submits the registration form
- **THEN** the submit button becomes disabled and shows a busy indicator until the next page loads

### Requirement: Account console carries Shortas branding
The Keycloak account console for the Shortas realm SHALL show the Shortas logo in its masthead. Its primary actions, links, active navigation, form controls and page typography SHALL use the Shortas colours and fonts.

#### Scenario: Opening the account console
- **WHEN** a user opens Social Logins from dashboard Settings
- **THEN** the account console shows the Shortas logo in place of the Keycloak logo, and its buttons, links, inputs and active navigation item use Shortas colours

### Requirement: Admin console carries Shortas branding
The Keycloak admin console SHALL show the Shortas logo in its masthead and SHALL use Shortas colours for primary actions, links and active navigation. This SHALL apply when administering the Shortas realm and when signed in to the master realm.

#### Scenario: Operator opens the admin console
- **WHEN** an operator signs in to the Keycloak admin console
- **THEN** the masthead shows the Shortas logo, and primary buttons, links and the active navigation item use Shortas colours

#### Scenario: Fresh environment
- **WHEN** Keycloak starts on a new environment from the repository's compose files and realm setup
- **THEN** the admin console uses the Shortas branding without any manual setting in the admin UI

### Requirement: Account console user menu shows the email
The account console's top-right user menu SHALL show the signed-in user's email (their username in this realm) instead of their first and last name. The console's pages SHALL still show and edit the first and last name. Realm setup SHALL apply this on every start, idempotently, to existing realms as well as new ones.

#### Scenario: User with a first and last name
- **WHEN** a user whose profile has a first and last name opens the account console
- **THEN** the user menu reads their email, and Personal info still shows their first and last name

#### Scenario: Setup runs again
- **WHEN** the realm setup container runs on a realm it has already configured
- **THEN** it changes nothing and reports that the user menu shows the email

### Requirement: Keycloak pages use the Shortas mark
Every Shortas-branded Keycloak page (the sign-in pages, the account console and the admin console) SHALL show the Shortas mark, the same mark as the landing page and dashboard, wherever it shows a Shortas logo, and SHALL declare the Shortas mark as its browser tab icon. No Keycloak page SHALL show the former lightning-bolt logo.

#### Scenario: Sign-in page on a wide screen
- **WHEN** a user opens the Shortas sign-in page on a viewport wide enough to show the branding panel
- **THEN** the branding panel shows the Shortas mark above the product name, with the tile's edge visible against the dark panel

#### Scenario: Sign-in page on a phone
- **WHEN** a user opens the Shortas sign-in page on a phone-width viewport, where the branding panel is hidden
- **THEN** the form card shows the Shortas mark above the page heading

#### Scenario: Console mastheads
- **WHEN** a user opens the account console, or an operator opens the admin console
- **THEN** the masthead logo is the Shortas mark followed by the lowercase "shortas" wordmark ending in an amber dot, as on the landing page and dashboard

#### Scenario: Tab icon
- **WHEN** a user has a sign-in page, the account console or the admin console open in a browser tab
- **THEN** the tab shows the same Shortas icon as the landing page and dashboard tabs
