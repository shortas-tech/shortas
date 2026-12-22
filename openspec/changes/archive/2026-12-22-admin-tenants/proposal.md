# Proposal

## Why

The admin panel counts workspaces and domains but can't open any. When a customer reports that a custom domain doesn't work, an administrator has to query the database, the router and DNS by hand to find out whether DNS, the certificate, the plan or a block is the cause.

## What Changes

- **Domains list:** every domain with its owner, DNS status, plan suspension and number of routes. Searchable by name or owner, with filters.
- **Domain page:** separate lines for DNS (with the reason and check times), certificate expiry, plan and owner, plus the DNS records the domain needs.
- **Workspaces list and page:** owner, members with roles and suspensions, pending invitations, and number of routes.
- **Routes list:** can be filtered by workspace.
- **Links:** the overview counts, user pages and route pages lead to the new pages.
- **Next check time:** the API stores the time of a domain's next DNS check, which the verification service already sends and the API ignores.

Everything is read-only. Not included: why a certificate could not be issued, a "check now" button, and changing, blocking or deleting domains and workspaces.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `admin-panel`: adds the domains and workspaces lists and pages. The overview links to them, the routes list gains a workspace filter, and the phone layout covers the new tables.
- `custom-domain-verification`: the time of the next check is recorded with a domain's status.

## Impact

- **API:** new `GET` endpoints under `admin/domains` and `admin/workspaces`, a `workspace` filter on `admin/routes`, and the handling of verification status messages. No migration: the column for the next check exists.
- **Admin panel:** four new pages, two navigation entries, and links on existing pages.
- **Other services:** no code changes. Opening a domain page reads from the router's API (certificate expiry) and the verification service (DNS settings).
- **Docs:** `docs/api/index.md` and `docs/deployment/admin-panel.md`.
- **Deployment:** the API before the admin panel.
