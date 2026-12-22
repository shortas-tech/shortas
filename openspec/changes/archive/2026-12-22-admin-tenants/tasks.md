# Tasks

## 1. API: domains

- [x] 1.1 Store the next check time from verification status messages (design 5); verify with tests for a message with and without it, and a repository test that a missing time clears the stored one
- [x] 1.2 Add the domains query with search, filters by DNS status, plan suspension and owner, and paging (design 1 and 7); verify with repository tests for each filter, shared domains, variants not counted, search characters taken literally, and pages with equal creation times
- [x] 1.3 Add `GET admin/domains`; verify with controller tests for non-administrators, invalid filter values and an invalid cursor
- [x] 1.4 Add `GET admin/domains/{id}` with certificate and DNS records (design 2); verify with controller tests for a valid, expired, missing and unreadable certificate, a service that doesn't answer in time, a shared domain and an unknown id
- [x] 1.5 Describe the endpoints in `docs/api/index.md`; verify the described fields against the tests from 1.2 to 1.4

## 2. API: workspaces

- [x] 2.1 Add the workspaces query and `GET admin/workspaces` with search, filters and paging; verify with repository tests for each filter, counts, a workspace without an owner and workspace ids in capitals, and with controller tests as in 1.3
- [x] 2.2 Add `GET admin/workspaces/{id}` and its paged `members` and `invitations` (design 6); verify with tests for suspended members, an expired invitation not yet marked, an unknown id, and that no response contains the token's hash
- [x] 2.3 Add the `workspace` filter to `admin/routes`; verify with repository tests, also combined with a status, and a controller test for an invalid id
- [x] 2.4 Describe the endpoints and the filter in `docs/api/index.md`; verify the described fields against the tests from 2.1 to 2.3

## 3. Admin panel

- [x] 3.1 Add the domains list with its navigation entry and cards on a phone; verify with page tests for the filters, search, paging, and the shared and suspended marks
- [x] 3.2 Add the domain page; verify with page tests for every DNS reason, an unknown reason, a next check that is due, overdue and unknown, each certificate state, unavailable DNS settings, a blocked owner, and a shared domain
- [x] 3.3 Add the workspaces list with its navigation entry; verify with page tests for the filters, search, paging and a workspace without an owner
- [x] 3.4 Add the workspace page with members and pending invitations; verify with page tests for suspended members, paging and no invitations
- [x] 3.5 Add the workspace filter to the routes list, named and removable; verify with a page test
- [x] 3.6 Link to the new pages from the overview, user and route pages; verify with page tests, including a route without a workspace
- [x] 3.7 Describe how to look into a domain problem in `docs/deployment/admin-panel.md`; verify that the described steps match the panel

## 4. Integration checks

- [x] 4.1 On the local stack, compare the pages of the existing custom and shared domain and of a workspace with the database, the router's certificate status and the verification service; verify that they match, that the next check time appears after a check, and that with the router's API stopped the domain page still loads with an unknown certificate; start it again afterwards
- [x] 4.2 Measure both lists on a throwaway database with 10,000 users, 20,000 workspaces, 10,000 domains and 500,000 routes; verify that a page, a search and a filter each take under one second and record the times in design.md
- [x] 4.3 Review the new pages at 1440, 1024 and 390 px; verify that nothing overflows or needs sideways scrolling on a phone
- [x] 4.4 Run the API and panel tests, the type check, the panel build and `openspec validate admin-tenants --strict`; verify that all pass

## Workflow follow-up

- Deploy the API before the admin panel.
