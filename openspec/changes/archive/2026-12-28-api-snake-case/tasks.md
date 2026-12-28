# Tasks

## 1. Checks that find missed names

- [x] 1.1 Add the test of design decision 6 that reads the generated OpenAPI description, without a list of names still allowed, because all groups below landed together. Verify that it fails for a camelCase field and for a camelCase parameter.
- [x] 1.2 Describe the query parameters of the administration API and any others that are missing. Verify by comparing the description with every place in `api/src/presentation/controllers` that reads a parameter.
- [x] 1.3 Add the middleware of design decision 4 and share its refusal with the public API. Verify with tests for a known, an unknown and a missing parameter, on a list, a single entry and a path below it, and that preflight requests still work.
- [x] 1.4 Add one function that reads `from` and `to` as dates or times. Verify with tests for both forms, a missing value and an unreadable one.

## 2. Public API

- [x] 2.1 Rename its parameters and fields, and remove the translation of rule field names (`RULE_FIELDS`). Verify with its tests, including an error about `days_of_week` and a refused `pageSize`.
- [x] 2.2 Update the guide's API section. Verify with the test that compares the guide with the router, and by running each example against the local stack.
- [x] 2.3 Update "What counts as a breaking change" and the other parts about the public API in `docs/develop/management-api.md`, and the module comment. Verify with the docs check.

## 3. Conversion events

- [x] 3.1 Read the new names in `conversion_events.rs`, answer with `event_id`, and report rejected fields by their new names. The stored record keeps its format. Verify with tests for each scenario of the `conversion-ingestion` spec, and that a record's JSON is unchanged apart from the rejected field's value.
- [x] 3.2 Send the new names from the generated script and take them as options of `shortas.track`. Verify with the script's browser tests, including `shortas.clickId()`.
- [x] 3.3 Update every place in the dashboard that shows code or sends test events, and the guide's page on conversion tracking. Verify by reporting an event from a page, one from a server and a refund against the local stack, copied from the dashboard and the guide.

## 4. Dashboard's API and dashboard

- [x] 4.1 Routes: rename types and parameters, refuse unknown fields, and let the route form send only what can be changed. Verify with tests for creating, editing, bulk requests, QR settings and a refused `destFormat` and `admin_blocked`, the unchanged tests of what is sent to the router, and the form's component tests.
- [x] 4.2 Statistics and clicks: rename parameters, use `from` and `to`, and give fixtures in the dashboard the API's types. Verify with tests for a refused `workspaceId` and an unreadable date, and the dashboard's analytics tests.
- [x] 4.3 Conversions: rename types, remove `camel_key`, write out the fields of `UpdateConversionDto`, and rename the fields named by validation errors together with the editor that reads them. Verify with tests that currencies stay unchanged and that the editor marks the right field, and that the MCP tests pass unchanged.
- [x] 4.4 Domains and certificates: rename types, refuse unknown fields including `is_shared`, and remove the dashboard's request to `/certificates/by-domain`, which doesn't exist. Verify with a test for each changed scenario of the `custom-domain-verification` spec, replacing the two that expect the field to be ignored.
- [x] 4.5 Workspaces, members, invitations, API keys, plans, billing, notifications and user: rename types and refuse unknown fields. Verify with their API and component tests, including Polar's webhook unchanged.
- [x] 4.6 Update the rest of `docs/develop/management-api.md` and the scripts `infra/custom/seed-dashboard-data.py`, `infra/custom/seed-paging-routes.py` and `ui/docs/screenshots/take.mjs`. Verify by running the scripts against the local stack, and with the docs check.

## 5. Administration

- [x] 5.1 Rename types, filters and the details of new audit entries, refuse unknown fields, and change the admin panel with them. Verify with the API's admin tests, a test that an old audit entry is still listed with its label, and the panel's tests.

## 6. Together

- [x] 6.1 Search `api/src` for quoted camelCase names and `rename_all = "camelCase"`. Verify that every remaining result is in the table of design decision 2.
- [x] 6.2 On the local stack, submit every form of the dashboard and the admin panel once, open each page, create a route with a condition, open it, and report a conversion for it. Verify that no request is answered with 400 and that the click and conversion appear.
- [x] 6.3 Run all tests of the API, Click Router, both UIs and the guide, both type checks, and `openspec validate api-snake-case --strict`. Verify that everything passes.
