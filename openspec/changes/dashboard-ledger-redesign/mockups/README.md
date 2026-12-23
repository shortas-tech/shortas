# Dashboard mockups

Made with the `agy-explore` skill in December 2026. Open them in a browser and
use the sidebar, or add the address to the file name. They are references for
look and layout, not code to copy. All names and figures are invented.

| File | Pages | Status |
|---|---|---|
| `analytics.html` | `#dashboard`, `#routes`, `#route`, `#compare` | **Chosen**: Statement with the switchable chart from Lens |
| `route-forms.html` | `#route-new`, `#route-edit`, `#route-qr` | **Chosen** |
| `manage.html` | `#domains`, `#workspaces`, `#clickstream` | **Chosen** |
| `conversions.html` | `#conversions`, `#conversion-new`, `#conversion`, `#conversion-install`, `#conversion-events` | **Chosen** |
| `account.html` | `#ai`, `#settings`, `#setup`, `#invite`, `#logged-out`, `#suspended`, `#sign-in-error` | **Chosen** |
| `statement.html` | `#dashboard`, `#routes` | First round: the ledger look |
| `lens.html` | `#dashboard`, `#routes` | First round: source of the switchable chart, and **chosen** for the top of the Dashboard: the row of tabs and the column beside the chart |
| `links-first.html` | `#dashboard`, `#routes` | First round, not chosen |

Each chosen file also holds the pages it started from, so only the pages
listed above count.

Known flaws, not to be carried over:

- `manage.html` names the DNS record `_shortas-challenge`. The real prefix
  comes from the API.
- World maps are a placeholder box; the real map stays.
- `conversions.html` has code blocks that the keyboard cannot scroll. They need
  to take focus.
