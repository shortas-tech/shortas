# Proposal

## Why

Plans can only be created, edited and deleted by calling the API by hand. Nothing warns that lowering a limit stops links for everyone on the plan, that renaming a plan's key breaks paid subscriptions, or that someone else changed the plan in the meantime.

## What Changes

- **Plans in the admin panel**: a list of plans with how many users are on each, and a page per plan to create, edit and delete it and to read its history.
- **Impact before saving**: changing a plan's values shows how many users are affected, which resources would be suspended or restored, and how many routes would stop or start redirecting. Nothing is stored until the administrator confirms. No reason is required, as for a user's plan today.
- **Default plan**: making another plan the default is an action of its own, with a confirmation that says whom it affects.
- **Edits don't overwrite each other**: a save is refused when the plan changed since it was opened.
- **BREAKING** (admin API): a plan's key can no longer be changed.
- **Paid plans**: a plan linked to a payment product can't be deleted. The panel marks these plans and says that the price shown here changes neither what is charged nor the landing page.
- **Usage on the user page**: how much of each limit a user has used and how much is suspended. The API already returns this.
- **Less work per save**: an edit that leaves every value as it was no longer re-checks everyone on the plan.
- Out of scope:
  - Workspace and domain pages, which will be the `admin-tenants` change.
  - Loading the landing page's prices from the API.
  - Linking plans to payment products from the panel; that stays in the deploy configuration.
  - Predicting who goes over a lower click limit: click counts live in another service, and that limit locks analytics but stops no links.
  - Moving everyone from one plan to another at once.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `admin-panel`: the plans list and plan page, the impact shown before an edit, and usage on a user's page.
- `plan-entitlements`: fixed plan keys, refusing outdated edits, and the impact of an edit.
- `billing`: a plan linked to a payment product can't be deleted.

## Impact

- **API** (`api/`): plan repository and admin plan controller, one new endpoint, more fields on `admin/plans`, `docs/api/index.md`. No migration.
- **Admin panel** (`ui/admin`): new pages, and changes to the user page and audit log.
- **Deployment**: API before panel, because the current API rejects the new field the panel sends.
- **Customer dashboard, landing page, billing-sync, router**: no change.
