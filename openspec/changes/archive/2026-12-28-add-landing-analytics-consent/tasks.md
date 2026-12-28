# Tasks

## 1. One address

- [x] 1.1 Redirect `www.` in `pages.js`, keeping path and query. Verify with function tests for a query, a path without a slash, repeated parameters, an address like `//example.com`, and a host without `www.`.

## 2. Consent

- [x] 2.1 Add `REACT_APP_GA_MEASUREMENT_ID` to the runtime settings, `entrypoint.sh` and the README of the landing page. Verify with tests for a valid, an empty and a malformed value, and for the template `G-XXXXXXXXXX`.
- [x] 2.2 Write the consent module: read, store, expire, version and in-memory fallback. Verify with tests for each scenario of "The choice is remembered".
- [x] 2.3 Build the banner after `ui/DESIGN.md`. Verify with component tests that both choices take one click, that ignoring it stores nothing, and that it is absent without a measurement ID.
- [x] 2.4 Add "Cookie settings" to the footer and open the banner at `/#cookie-settings`. Verify with tests that the current choice is shown and that closing keeps it.
- [x] 2.5 Check the banner at 360px, 768px and 1440px, with the keyboard only and with a screen reader's view of the page. Verify with screenshots that "Start free" in the header is not covered.

## 3. Google Analytics

- [x] 3.1 Load the script after acceptance with the settings from design decision 4, checked against Google's documentation. Verify with tests that no script element exists before acceptance or after rejection.
- [x] 3.2 Stop measuring and delete the cookies on withdrawal. Verify with tests for withdrawing and for accepting again.
- [x] 3.3 Send `start_free` and `select_plan` from the calls to action. Verify with tests that nothing is sent without consent and that the plan is right.

## 4. Policies

- [x] 4.1 Add Google Analytics to the privacy policy, and its cookies and `shortas.consent` to the cookie policy with a link to the settings. Verify each name and period against Google's documentation and the settings in the code.

## 5. Deployment

- [x] 5.1 Pass the measurement ID in Terraform and the Compose files, empty by default, with the template in the example files. Verify with `terraform test`, `terraform validate` and `docker compose config`; nothing is deployed.
- [x] 5.2 Describe in `docs/operate/deployment.md` the settings in the Google Analytics property and how to turn analytics on and off. Verify that the docs checks pass.

## 6. Integration

- [x] 6.1 Run the built landing page with the ID `G-TEST000000` in a real browser, with requests to Google intercepted: first visit, reject, accept, withdraw, a policy page. Verify that Google is contacted only after "Accept", with the settings from design decision 4, and that `_ga` cookies set by hand are deleted on withdrawal.

## Workflow follow-up

- The owner creates the property, accepts Google's data processing terms and has the policy texts reviewed.
- With the real ID in `dev`, check in a browser that the cookies have the names, host and period the cookie policy gives.
- Then publish the policies and set the measurement ID in `prod`.
