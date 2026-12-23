# Design

## Context

See proposal.md for motivation. The admin panel is its own Create React App with plain CSS: one stylesheet (`src/index.css`, 1,906 lines), 13 pages and a few shared components. It shares no code with the dashboard, and each app is built into its own container.

The panel's behaviour is covered by tests that find text, roles and labels, with one exception: a test selects `.mono` and `[data-label="Used"]`. jsdom applies no layout, so layout has to be checked in a browser.

`mockups/` settles the Overview, Review and a user's page, and with them the shell, section, table, dialog and notice. The other pages follow from those and from "Dashboard rules" in `ui/DESIGN.md`.

## Goals / Non-Goals

**Goals:**
- One set of ledger classes, with the dashboard's names and values, used by every admin page.
- Less CSS than today. No card, pill or shadow styles left except for dialogs.

**Non-Goals:**
- Pixel equality with the mockups. Their known flaws are listed in `mockups/README.md`.
- A dark theme, or tokens prepared for one.
- New behaviour in pages that only change their look.

## Decisions

### Copy the dashboard's ledger values, don't share them
The needed tokens and classes (`.ledger-section`, `.ledger-head`, `.ledger-table`, `.ledger-row`, `.figures`, `.status-label`, `.field` and the spacing and row-height steps) are written into the admin's `index.css` under the dashboard's names, light values only. Someone who knows one app then knows the other.

Alternatives: a shared package, which needs a build step and changes to both containers; or importing the dashboard's `DesignSystem.css`, which has far more than the panel needs and which Create React App does not import from outside `src`. If the copies drift in practice, sharing can be a change of its own.

### Move page by page, then delete
New classes are added beside the old ones, each page moves over, and the old styles go last. Every step leaves a working panel. The branch is released once.

### Shell
The sidebar is 232px and light, with the dashboard's active marker. The 4px ink bar is a border at the top of the shell and stays in view. The label is text, "Admin", so the mark does not depend on colour. Below 768px the sidebar becomes a drawer: `inert` while closed, with its own focus handling. That breakpoint replaces today's 860px, so tablets keep the sidebar.

### Shared components instead of repeated markup
- `LedgerSection`, as in the dashboard: rule, heading, summary, controls.
- `Address`: puts a `<wbr>` after `/`, `.`, `-` and `=`, so an address wraps between its parts and copies as plain text. `overflow-wrap: anywhere` stays as the last resort for a part wider than its column. It never makes a link itself, because flagged addresses must not be links.
- `StatusLabel`, for the badges of routes, domains, users and plans.
- `LoadState` and `NoMatch` replace the copies of loading and error markup in the pages.

`ConfirmDialog` keeps its logic and focus handling. Only its markup and styles change.

### Tables
Wide screens keep real tables. Below 768px the same rows are stacked lines with labels from `data-label`, two values per line where they are short. Changing `display` removes a table's meaning for some screen readers, so those tables carry explicit roles, as in the dashboard.

Between 768px and about 1200px the routes, users and domains tables do not fit beside the sidebar with one column per value. There, related values share a cell: short link over destination, workspace over owner. Alternative: scroll the table sideways, which hides the last columns, today's problem.

### Overview
The review row uses the amber edge that already means "waits for you", not red. Bars have a least width, so 2 of 1,000 is still visible. When the API is older than the panel and sends no waiting count, the row is left out, as today.

### Review
Entries are a list, not a table: the evidence needs the width, and the decisions have a fixed place on the right, or below on phones. Neither button is red. Keeping a route blocked is the safe choice, and allowing one is confirmed with the evidence in view. The page shows no total, because the queue is paged and the API sends none.

### User page
The order is plan and entitlements, owned workspaces, access, history. A block is shown once, at the top with Unblock; Access then only points to it. The same notice is used on a blocked route's page.

### Threat names
A small map in the admin has the dashboard's words: `MALWARE` "malware", `SOCIAL_ENGINEERING` "phishing", `UNWANTED_SOFTWARE` "unwanted software". Only the display changes. Decisions still send the API's codes back, because they are compared with the current findings.

The approved mockup says "Social engineering". The dashboard's word is used instead, so that administrators and customers talk about the same block in the same words.

### Font
Inter and JetBrains Mono load from Google Fonts, as in the dashboard and on the landing page. JetBrains Mono is for addresses and keys only; email addresses are plain text.

## Risks / Trade-offs

- [Block user is further down in an emergency] → It is one section above the history, and blocking a route from the review queue is unchanged.
- [A mistake in the restyle hides an action or a warning] → The tests are repaired before anything else and stay green after each page. The rarely seen states are named in the tasks.
- [Copied values drift from the dashboard] → Same names, and `ui/DESIGN.md` says where they come from.
- [Fonts from Google are blocked on an administrator's network] → The system font is used, as today.
- [Threat names shown in words no longer match the codes in logs] → The audit log keeps the codes in its stored data.

## Migration Plan

Deploy the admin container as usual. No data, settings or addresses change. To roll back, deploy the previous image.
