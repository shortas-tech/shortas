# Tasks

## 1. Plans

- [ ] 1.1 Add `api` to `EntitlementKey` and a migration that sets it for the seeded plans where it is missing (Free off, Pro and Agency on). Verify with tests of the seeded values, a grant, and a plan an administrator had already edited.
- [ ] 1.2 Check how the previous version reads a plan that has the unknown key `api`, and add the answer to the migration plan in design.md. Verify by running the previous API against the migrated database.
- [ ] 1.3 Count `api` in the preview of a plan edit, and show it in the admin panel's plans, grants and preview. Verify with the preview tests and the admin panel's tests.
- [ ] 1.4 Show API access on the dashboard's plan card, and describe the entitlement and whose plan counts in `docs/develop/management-api.md`. Verify with the plan card's test and the docs check.

## 2. Keys

- [ ] 2.1 Add the table `api_keys`, the entity (format, hash, comparison, expiry, rotation) and the repository. Verify with tests for each secret during and after an overlap, a second rotation, expiry, and that no key is stored in clear.
- [ ] 2.2 Limit a person to 10 active keys per workspace. Verify with a test that creates two at the same time when one place is left.
- [ ] 2.3 Delete a person's keys when they leave or are removed, in the same transaction, and a workspace's keys with it. Verify with repository tests, including joining again.
- [ ] 2.4 Add the endpoints to create, list, rotate and revoke keys with the rules for roles and plan. Verify with a test for each scenario of the `api-keys` spec, for Owner, Admin, Member and someone outside.

## 3. Using keys

- [ ] 3.1 Accept keys in the sign-in middleware: empty roles, email from the directory, no update of the directory, blocked users, Terms, last use, and refusal at `/mcp`. Verify with tests for each, one that an administrator's directory entry is unchanged, and one that no log line contains the key.
- [ ] 3.2 Add the table of public requests and the middleware that refuses others, read-only writes, missing membership and missing `api`. Verify with a test that goes through every route of the router and finds that each one outside the table refuses keys.
- [ ] 3.3 Confine requests by path, query and link ID. Verify with the test that uses a key across workspaces for every request in the table, and fails for a request without a case.
- [ ] 3.4 Confine requests by body: creating, editing and bulk. Verify with tests for another workspace, a cleared workspace, a missing one, and a bulk request with one foreign link.
- [ ] 3.5 Limit the lists of workspaces and domains, and single domains, to the key's workspace. Verify with a test for an Admin with own domains.
- [ ] 3.6 Leave out IP addresses in click data read with a key. Verify that the key's answer has none and the dashboard's is unchanged.
- [ ] 3.7 Generate missing short paths in bulk requests. Verify with a test of several links without paths on one domain, and that the routes limit still refuses all or none.
- [ ] 3.8 Give keys their own allowance per person and compute `Retry-After`. Verify with tests for two keys, the dashboard beside a busy key, and waiting as told.
- [ ] 3.9 Describe sign-in with keys, the table of public requests and how to add one in `docs/develop/management-api.md`, and in `docs/operate/admin-panel.md` that blocking a user stops their keys while disabling their sign-in doesn't. Verify with the docs check.

## 4. Dashboard

- [ ] 4.1 Add the API keys page with its list, empty state and locked state, and its entry in the navigation. Verify with component tests for Owner, Member and a workspace without `api`, and by looking at it at 360px and 1920px, in light and dark.
- [ ] 4.2 Add creating, rotating and revoking, with the key shown once, a copy button, and the API's address. Verify with component tests, by keyboard, and by using a created key against the local stack.

## 5. Guide and landing page

- [ ] 5.1 Turn the API page into the section of design decision 9 and remove the link to Swagger. `/api/` keeps working. Verify that the guide builds and its tests pass, with the test for the Swagger link replaced by one that finds no such link.
- [ ] 5.2 Fill in the API's address from `env.js`, with readable text when it is missing. Verify with a test for both.
- [ ] 5.3 Add the test that compares the guide with the table of public requests, and run it in CI for changes to `api/` and to the guide. Verify by adding a request on each side and seeing the test fail and name it.
- [ ] 5.4 Run every example of the section against the local stack and correct what differs. Verify that each command works as written.
- [ ] 5.5 Add API access to the guide's plan table and to the landing page's pricing. Verify with the landing page's tests and both builds.

## 6. Together

- [ ] 6.1 On the local stack, follow the guide as a new Pro customer: create a key, create a link, open it, read its statistics, rotate, revoke. Then downgrade the Owner and upgrade again. Verify each step against the specs.
- [ ] 6.2 Run all tests of the API, dashboard, admin panel, guide and landing page, and `openspec validate add-api-keys --strict`. Verify that everything passes.
