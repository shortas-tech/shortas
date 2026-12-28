# Proposal

## Why

Our APIs mix two ways of writing names. Statistics, the user profile, rule conditions and the MCP tools use snake_case; routes, workspaces, conversions, administration and the public API use camelCase. `/stats/daily` even takes `fromDate` and answers `total_clicks`. The public API and conversion events are the parts customers build on, and their names can't change once customers have keys. There are no live customers yet, so now is the time.

## What Changes

- **BREAKING:** JSON fields and query parameters are in snake_case in the dashboard's API, the administration API and the public API. URL paths keep their hyphens, such as `/api-keys`.
- **BREAKING:** conversion events use `event_id`, `external_id`, `click_id`, `refund_id` and `occurred_at`, over HTTP and in the options of `shortas.track`. The function `shortas.clickId()` keeps its name.
- **BREAKING:** a period is always `from` and `to`. `fromDate`, `toDate`, `fromHour`, `toHour`, `startDate` and `endDate` disappear.
- **BREAKING:** filters of the administration API that take an ID say so: `workspace_id`, `plan_id`, `owner_id`, `actor_id`, `target_id`.
- The dashboard's and the administration API refuse fields and parameters they don't know, as the public API already does. An unreadable date is refused too, instead of being ignored.
- As a consequence, a request that asks for a domain to be shared is refused. Today the field is ignored and the domain is created unshared.
- The dashboard, the admin panel, the seed and screenshot scripts, the customer guide and the documentation follow.

Out of scope:
- Where the workspace ID goes, and that every route needs a workspace. That is the next change, `workspace-scoped-api`. Here `workspaceId` only becomes `workspace_id`.
- Messages and APIs between our own services, which customers never see.
- Values such as `Active`, `Owner` or `VALIDATION_ERROR`.
- The MCP tools, which already use snake_case.

## Capabilities

### New Capabilities

- `api-format`: how requests and answers of our HTTP APIs are written: names, periods, and what happens with names an API doesn't know.

### Modified Capabilities

- `conversion-ingestion`: the names of an event's fields become part of the specification.
- `custom-domain-verification`: a request that asks for a shared domain is refused instead of being accepted without that field.

## Impact

- **API** (`api/`): request and answer types, query parameters, the generated OpenAPI description, field names in validation errors, and the JSON of new audit entries.
- **Click Router** (`redirect/click-router`): reading of conversion events, and the generated script.
- **Dashboard and admin panel:** types, requests and tests.
- **Guide and docs:** the API section, conversion tracking, and `docs/develop/management-api.md`.
- **Scripts:** `infra/custom/seed-*.py`, `ui/docs/screenshots/take.mjs`.
- No new dependencies and no database migration. The API, both UIs and Click Router have to be deployed together.
