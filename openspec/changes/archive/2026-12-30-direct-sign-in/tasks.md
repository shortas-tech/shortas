# Tasks

## 1. Dashboard

- [x] 1.1 Send visitors without a session straight to sign-in and back to the address they opened, with `/logged-out` and invitations as in the design, and without the check once per tab. Verify with tests for `auth.ts` and `App` for each kind of address, including a session from another tab, and that upgrade intents still reach the checkout
- [x] 1.2 Add `/signup`: a quiet check for a session, then the register form on Keycloak and Cognito. Verify with tests for a session, `login_required` and `interaction_required`, and for the address built for each provider
- [x] 1.3 Show "Sign-in is unavailable" when an attempt fails or is unknown, without starting another. Verify with a test that a failed callback causes no redirect and that "Try again" does
- [x] 1.4 Replace the history entry on automatic redirects. Verify with a test, then run all dashboard tests, the type check and lint

## 2. Landing page

- [x] 2.1 Add "Log in" to the header, and to the mobile menu on narrow screens. Verify with header tests, and by looking at it at 360, 768, 901 and 1280 pixels: nothing wraps or overflows
- [x] 2.2 Lead "Start free" in the header, hero and closing section and the Free plan's "Get started" to `/signup`, also when the configured address ends with a slash. Verify with tests that these links are right, that Pro, Agency and "Connect an assistant" are unchanged, and that "Log in" sends no `start_free`
- [x] 2.3 Update the row for `REACT_APP_DASHBOARD_URL` in `ui/landing/README.md`. Verify with `python3 .github/scripts/check-docs.py`, all landing page tests and the build

## 3. The whole

- [x] 3.1 In a browser, with the real landing page, dashboard and Keycloak on a separate local stack: "Start free" and "Log in" with and without a session, registering, switching from the register form to sign-in, `/ai`, an invitation, signing out, a second tab, and going back. Verify that each scenario in the specs holds
- [x] 3.2 On the same stack, stop Keycloak and open the dashboard, and come back with an outdated attempt. Verify that the error page appears, that nothing loops, and that "Try again" works once Keycloak runs
