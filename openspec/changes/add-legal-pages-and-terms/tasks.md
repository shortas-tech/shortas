# Tasks

## 1. Landing site with several pages

- [x] 1.1 Make `publish-site.sh` recognize pages by `404.html` and use `static` or `_astro` for hashed files, keeping an `asset-manifest.json` that the image brings. Verify by running it with a stubbed `aws` against builds of the landing page, the dashboard and the guide.
- [x] 1.2 Give the Terraform kind `pages` the caching of `/static/*` and the icons, and switch `landing` to it. Verify with `terraform test`, `terraform validate` and the function tests; nothing is deployed.
- [x] 1.3 Add a 404 page and answer unknown addresses with it in nginx. Verify in the container that `/pricng` gives 404, `/` gives 200, and the security headers are still there.

## 2. Policy pages

- [x] 2.1 Build `legal/*.md` into static pages (design decision 5), with published pages only, details from `legal/company.json`, and a failure on `[TODO` or template details. Show drafts with a notice in the development server. Verify with tests for a published page, a draft, a placeholder, template details and an earlier version of the Terms.
- [x] 2.2 Add `legal/company.json` as a template with the name "Shortas Ltd". Verify that the build passes with all pages as drafts and fails when one is marked as published.
- [x] 2.3 Style the pages after `ui/DESIGN.md`, with version, date and a way back. Verify with screenshots at 360px and 1440px, and with JavaScript off.
- [x] 2.4 Draft the privacy policy and the cookie policy from the table in design.md, with the company's fields. Verify each period and storage entry against the code.
- [x] 2.5 Draft the Terms and the DPA with its list of subprocessors. Verify the list against the services used in `infra/aws` and `infra/hetzner`, and Polar.
- [x] 2.6 Add the published policies to the landing footer. Verify with tests that drafts are not linked and published pages are.

## 3. Acceptance in the API

- [x] 3.1 Add the `terms_acceptances` table and a repository. Verify with database tests that a second acceptance keeps the first time and that another version adds a record.
- [x] 3.2 Add the `[terms]` settings and describe them in `api/README.md` and the example files. Verify with settings tests, including the empty default.
- [x] 3.3 Add the state to `GET /user/me` and the endpoint to accept. Verify with tests for accepting, accepting twice, and an outdated version (409).
- [x] 3.4 Refuse other requests with `TERMS_NOT_ACCEPTED` after the check for suspension. Verify with tests for each exempt path, a path that only looks exempt, a blocked user, acceptance counting at once, a failed lookup, and no configured version.
- [x] 3.5 Give MCP callers a message with the dashboard's address. Verify with a test over every tool, like the one for blocked users.
- [x] 3.6 Describe the code and the endpoint in `docs/develop/management-api.md` and the guide's API and AI assistants pages. Verify that the docs checks pass.

## 4. Dashboard

- [x] 4.1 Add the acceptance screen and show it before setup, invitations and workspaces. Verify with component tests for a new user, an invited member, a chosen plan, an unticked box, signing out and a 409.
- [x] 4.2 Bring the screen back on `TERMS_NOT_ACCEPTED`, saying that the Terms have changed if the user accepted an earlier version. Verify with a test for an open tab.
- [x] 4.3 Add `REACT_APP_LANDING_URL` and use it for the footer links. Verify with footer tests with and without the setting.
- [x] 4.4 Check the screen at 360px and 1440px, light and dark, and with the keyboard only. Verify with screenshots.

## 5. Fonts

- [x] 5.1 Serve fonts from packages in the landing page, policy pages, dashboard and admin panel, and remove the Google links. Verify that the builds contain no `fonts.googleapis.com` or `fonts.gstatic.com`, and compare screenshots before and after.
- [x] 5.2 Put the fonts and their licences into the three Keycloak themes. Verify in a local Keycloak that sign-in, account and admin console load them without a request to Google.

## 6. Guide and deployment

- [x] 6.1 Link to Terms and Privacy at the end of every guide page, with `data-env-link`. Verify with the guide's tests that they are hidden without a landing address.
- [x] 6.2 Pass `REACT_APP_LANDING_URL` and the Terms settings in Terraform and the Compose files, all empty by default. Verify with `terraform validate` and `docker compose config`.
- [x] 6.3 Describe in `docs/operate/deployment.md` how to publish the policies, turn on acceptance and release a new version of the Terms. Verify by following it locally.

## 7. Integration

- [x] 7.1 Run through it locally with a version set: sign up, accept, use the dashboard, raise the version, accept again. Verify that a short link redirects throughout.

## Workflow follow-up

- The owner registers a legal entity, replaces the template in `legal/company.json`, and has the texts reviewed.
- Then publish the pages and set the version, as in design.md, Migration Plan.
