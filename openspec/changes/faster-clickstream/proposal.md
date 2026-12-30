# Proposal

## Why

The Clickstream page gets slower with every click a workspace has. To list the newest 100 clicks, ClickHouse reads most of the workspace's clicks, and the page asks again every 5 seconds even if the last answer hasn't come. The next deployment starts with an empty analytics database, so the tables can be put right now without moving any data.

## What Changes

- Single clicks are stored by workspace and time, so the newest ones are found quickly.
- **BREAKING** Single clicks are kept for 6 months instead of 13. Statistics are still kept without limit. The policies say the same.
- The ClickHouse migrations are reviewed and flattened from five files into three: clicks, click statistics, conversions. This also removes a moment during every deployment in which conversion statistics by variant could fail.
- The newest clicks are looked for in the last day first, then in the last 7 days, then in the whole period. The result is the same.
- The list of clicks no longer comes with a total count. The Management API never passed it on.
- The Clickstream page waits for an answer before it asks again, pauses in a hidden tab, and keeps showing its clicks when a reload fails.
- **BREAKING** An analytics database from before this change can't be updated. It has to be reset, and its clicks, statistics and conversions are lost.

Not part of this change: filters and search over all clicks (they look at the 100 clicks on the page, as today), and the PostgreSQL migrations.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `click-analytics`: single clicks are kept for 6 months, and the list of clicks has no total count.
- `click-analytics-views`: how the Clickstream page updates itself.

## Impact

- **ClickHouse:** `redirect/click-aggregator-api/migrations` and `scripts/apply_migrations.sh`
- **Click Aggregator API:** the list of clicks, country statistics, and trackable clicks per variant
- **Management API:** its client for the list of clicks. The public API's answer stays the same.
- **Dashboard:** the Clickstream page
- **Policies:** the privacy policy and the data processing agreement, which is part of the Terms
- **Operations:** the READMEs of both Hetzner setups. Every environment with an older database has to be reset once.
- **`hetzner-cluster`** builds on these migrations to create replicated tables. It only changes the engine names, so it isn't affected.
