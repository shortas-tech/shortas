# Proposal

## Why

The landing page has no way in for people who already have an account. Everyone who clicks "Start free" without a session first sees "You're Logged Out", even if they never had an account, and needs two more clicks to reach the register form.

## What Changes

- The landing page's header gets a "Log in" link next to "Start free". On phones it is in the menu.
- "Start free" and the Free plan's "Get started" lead to the register form. "Log in" leads to the sign-in form. With a session, either opens the dashboard at once.
- The dashboard sends visitors without a session straight to the sign-in form, and afterwards to the page they opened. The signed-out page appears only after signing out, or when a session has ended while the dashboard was open.
- When signing in fails, the dashboard says so and offers to try again.

Not part of this change: how long sessions last, the look of the sign-in and register forms, the admin panel, and where the landing page's Pro, Agency and AI assistant buttons lead.

## Capabilities

### New Capabilities

- `dashboard-sign-in`: what a visitor without a session sees when they open the dashboard, and how they get to the register and sign-in forms

### Modified Capabilities

- `landing-page`: the header offers "Log in", and "Start free" leads to the register form

## Impact

- **Landing page:** header, hero, closing section and the Free plan
- **Dashboard:** starting the session, and a new address `/signup`
- **Identity providers:** no new settings. Keycloak and Cognito both offer a direct way to the register form.
- **API and database:** none
