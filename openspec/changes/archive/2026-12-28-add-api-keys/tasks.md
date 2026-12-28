# Tasks

## 1. Plans

- [x] 1.1 Add `api` to `EntitlementKey` and a migration that sets it for the seeded plans where it is missing (Free off, Pro and Agency on). Verify with tests of the seeded values, a grant, and a plan an administrator had already edited.
- [x] 1.2 Check how the previous version reads a plan that has the unknown key `api`, and add the answer to the migration plan in design.md. Verify by running the previous API against the migrated database.
- [x] 1.3 Count `api` in the preview of a plan edit, and show it in the admin panel's plans, grants and preview. Verify with the preview tests and the admin panel's tests.
- [x] 1.4 Show API access on the dashboard's plan card, and describe the entitlement and whose plan counts in `docs/develop/management-api.md`. Verify with the plan card's test and the docs check.

## 2. Keys

- [x] 2.1 Add the table `api_keys`, the entity (format, hash, comparison, expiry, rotation) and the repository. Verify with tests for each secret during and after an overlap, a second rotation, expiry, and that no key is stored in clear.
- [x] 2.2 Limit a person to 10 active keys per workspace. Verify with a test that creates two at the same time when one place is left.
- [x] 2.3 Delete a person's keys when they leave or are removed, in the same transaction, and a workspace's keys with it. Verify with repository tests, including joining again.
- [x] 2.4 Add the endpoints to create, list, rotate and revoke keys with the rules for roles and plan. Verify with a test for each scenario of the `api-keys` spec, for Owner, Admin, Member and someone outside.

## 3. Shared code

- [x] 3.1 Move the form of a link, rules, checks of path and destination, bulk creation and date ranges from `presentation/mcp` to `application/links`, without changing the tools. Verify that the MCP tests pass unchanged, apart from their imports.

## 4. Public API

- [x] 4.1 Add `KeyAuth` with the checks and answers of design decision 3, and last use. Verify with a test for each row of its table, one that an administrator's directory entry is unchanged, and one that no log line contains the key.
- [x] 4.2 Add the router at `/public/v1`, built from a list of requests, without CORS. Refuse keys at `/api/v1` with a message about the public API. Verify that a key gets 401 at `/api/v1`, `/api/v1/admin` and `/mcp`, and that a user's token gets 401 at `/public/v1`.
- [x] 4.3 Give the public API its own allowance per person and compute `Retry-After`. Verify with tests for two keys, the dashboard beside a busy key, and waiting as told.
- [x] 4.4 Add listing, reading, creating, editing and deleting links. Verify with a test for each scenario of the spec, including unknown fields, a domain the workspace can't use, and a link with other routing.
- [x] 4.5 Add bulk creation. Verify with tests for failing entries named by position, generated paths, 101 links, and the `routes` limit reached halfway.
- [x] 4.6 Add statistics and breakdowns. Verify that the figures equal the dashboard's for the same period, that days without clicks are zero, and the refusal over the click limit.
- [x] 4.7 Add conversions, domains and the workspace. Verify that no answer has a secret key, that an Admin's own domains are missing, and the refusal without `conversions`.
- [x] 4.8 Add the test that uses a key of one workspace with IDs of another for every request that takes one. Verify that it fails when a request has no case.
- [x] 4.9 Describe the public API, what counts as a breaking change and how to add a request in `docs/develop/management-api.md`, and in `docs/operate/admin-panel.md` that blocking a user stops their keys while disabling their sign-in doesn't. Verify with the docs check.

## 5. Dashboard

- [x] 5.1 Add the API keys page with its list, empty state and locked state, and its entry in the navigation. Verify with component tests for Owner, Member and a workspace without `api`, and by looking at it at 360px and 1920px, in light and dark.
- [x] 5.2 Add creating, rotating and revoking, with the key shown once, a copy button, and the API's address. Verify with component tests, by keyboard, and by using a created key against the local stack.

## 6. Guide and landing page

- [x] 6.1 Turn the API page into the section of design decision 9 and remove the link to Swagger. `/api/` keeps working. Verify that the guide builds and its tests pass, with the test for the Swagger link replaced by one that finds no such link.
- [x] 6.2 Fill in the API's address from `env.js`, with readable text when it is missing. Verify with a test for both.
- [x] 6.3 Add the test that compares the guide with the router's list of public requests, and run it in CI for changes to `api/` and to the guide. Verify by adding a request on each side and seeing the test fail and name it.
- [x] 6.4 Run every example of the section against the local stack and correct what differs. Verify that each command works as written.
- [x] 6.5 Add API access to the guide's plan table and to the landing page's pricing. Verify with the landing page's tests and both builds.

## 7. Together

- [x] 7.1 On the local stack, follow the guide as a new Pro customer: create a key, create a link, open it, read its statistics, rotate, revoke. Then downgrade the Owner and upgrade again. Verify each step against the specs.
- [x] 7.2 Run all tests of the API, dashboard, admin panel, guide and landing page, and `openspec validate add-api-keys --strict`. Verify that everything passes.
