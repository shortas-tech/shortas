# Proposal

## Why

The admin panel does its main jobs, but some actions are too easy to trigger by accident, some blocks are hard to understand or lift, and parts of its spec are not met. An administrator handling an abuse report cannot find a route by pasting its short URL, and picking a plan in a dropdown changes a customer's limits at once.

## What Changes

- **Finding routes and users**
  - Searching routes by a pasted short URL finds the route.
  - The routes list gets the domain filter the spec already requires.
  - The users list shows each user's grants, as the spec already requires.
- **Safer plan and grant changes**
  - Changing a plan, or setting or removing a grant, asks for confirmation first and shows which effective values change. No reason is required.
- **Clearer blocks**
  - The dialog for blocking a user states how many routes stop redirecting.
  - The routes list tells a blocked route from a route whose Owner is blocked.
  - Unblock is offered whenever a route has a block it can lift, even if the route is also suspended by plan or its Owner is blocked. The dialog says what will still stop the route afterwards.
- **Readable audit**
  - Entries name their target (email, short URL or plan name) instead of only its ID, and describe changes in words instead of raw JSON.
  - A user's or route's history can be read past its first page.
- **Paging on every table that can grow**: Previous and Next replace "Load more" on users, routes and audit, and are added to history, owned workspaces and users by plan.
- **Phone layout**: the wide tables become cards, and the navigation takes less of the screen.
- **Layout fixes**: defects found by reviewing the running panel at desktop and phone widths.

Out of scope, each planned as its own change: a review queue and bulk blocks; a plan editor and workspace and domain pages.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `admin-panel`: short URL search and Owner blocks in the routes list; confirmation of plan and grant changes; impact shown before a user block; when Unblock is offered and what it says; paging of every table that can grow
- `admin-audit`: entries name their target and describe the change in words; the whole history of a user or route can be read

## Impact

- **API** (`api/`): additions to the responses of `GET /admin/users`, `/admin/routes` and `/admin/audit`; wider matching for `q` and `domain` on `/admin/routes`. No endpoint is removed and no existing field changes.
- **Database**: no migration.
- **Admin app** (`ui/admin`): users, routes, user, route and audit pages, and the dialogs.
- **Docs**: the admin endpoints in `docs/api/index.md`.
- **Router, dashboard, MCP server**: no change.
