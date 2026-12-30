-- Pre-aggregated click stats, filled from click_stream by materialized views.
--
-- Each view writes to an explicit AggregatingMergeTree table, where:
--   * every column the view groups by is in ORDER BY, so merges never pick an
--     arbitrary value for a breakdown column;
--   * counts are SimpleAggregateFunction(sum, ...): read them with sum();
--   * distinct counts are uniqCombined states: read them with
--     uniqCombinedMerge(). Adding up distinct counts over-counts.
--
-- Keys start with workspace_id, route_id, owner_id. A route belongs to one
-- workspace and one owner, so owner_id adds no rows; it keeps owner filters
-- exact. These tables are small and read on every dashboard load, so they stay
-- on the default (local) storage and are never deleted.

-- Hourly totals, split by bot flag. Serves hourly stats and traffic type.
CREATE TABLE IF NOT EXISTS clicks_hourly (
    workspace_id String,
    route_id String,
    owner_id String,
    hour DateTime('UTC'),
    is_bot UInt8,
    total_clicks SimpleAggregateFunction(sum, UInt64),
    unique_clicks SimpleAggregateFunction(sum, UInt64),
    unique_ips AggregateFunction(uniqCombined, String)
) ENGINE = AggregatingMergeTree
PARTITION BY toYYYYMM(hour)
ORDER BY (workspace_id, route_id, owner_id, hour, is_bot);

CREATE MATERIALIZED VIEW IF NOT EXISTS clicks_hourly_mv TO clicks_hourly AS
SELECT
    workspace_id,
    route_id,
    owner_id,
    toStartOfHour(created) AS hour,
    is_bot,
    count() AS total_clicks,
    sum(is_unique) AS unique_clicks,
    uniqCombinedState(ip) AS unique_ips
FROM click_stream
GROUP BY workspace_id, route_id, owner_id, hour, is_bot;

-- Daily totals. Serves daily stats and route performance.
CREATE TABLE IF NOT EXISTS clicks_daily (
    workspace_id String,
    route_id String,
    owner_id String,
    date Date,
    total_clicks SimpleAggregateFunction(sum, UInt64),
    unique_clicks SimpleAggregateFunction(sum, UInt64),
    bot_clicks SimpleAggregateFunction(sum, UInt64),
    unique_ips AggregateFunction(uniqCombined, String),
    countries AggregateFunction(uniqCombined, String),
    device_types AggregateFunction(uniqCombined, String)
) ENGINE = AggregatingMergeTree
PARTITION BY toYYYYMM(date)
ORDER BY (workspace_id, route_id, owner_id, date);

CREATE MATERIALIZED VIEW IF NOT EXISTS clicks_daily_mv TO clicks_daily AS
SELECT
    workspace_id,
    route_id,
    owner_id,
    toDate(created) AS date,
    count() AS total_clicks,
    sum(is_unique) AS unique_clicks,
    sum(is_bot) AS bot_clicks,
    uniqCombinedState(ip) AS unique_ips,
    uniqCombinedStateIf(toString(country), country != '_unknown') AS countries,
    uniqCombinedStateIf(toString(device_family), device_family != '_unknown') AS device_types
FROM click_stream
GROUP BY workspace_id, route_id, owner_id, date;

-- Daily totals per destination.
CREATE TABLE IF NOT EXISTS clicks_destinations_daily (
    workspace_id String,
    route_id String,
    owner_id String,
    date Date,
    dest String,
    total_clicks SimpleAggregateFunction(sum, UInt64),
    unique_clicks SimpleAggregateFunction(sum, UInt64)
) ENGINE = AggregatingMergeTree
PARTITION BY toYYYYMM(date)
ORDER BY (workspace_id, route_id, owner_id, date, dest);

CREATE MATERIALIZED VIEW IF NOT EXISTS clicks_destinations_daily_mv TO clicks_destinations_daily AS
SELECT
    workspace_id,
    route_id,
    owner_id,
    toDate(created) AS date,
    dest,
    count() AS total_clicks,
    sum(is_unique) AS unique_clicks
FROM click_stream
GROUP BY workspace_id, route_id, owner_id, date, dest;

-- Daily totals per country, for clicks with a known one. Cities are kept in
-- the raw clicks only: they would split each country into one row per city.
CREATE TABLE IF NOT EXISTS clicks_geo_daily (
    workspace_id String,
    route_id String,
    owner_id String,
    date Date,
    country LowCardinality(String),
    continent LowCardinality(String),
    total_clicks SimpleAggregateFunction(sum, UInt64),
    unique_clicks SimpleAggregateFunction(sum, UInt64),
    unique_ips AggregateFunction(uniqCombined, String)
) ENGINE = AggregatingMergeTree
PARTITION BY toYYYYMM(date)
ORDER BY (workspace_id, route_id, owner_id, date, country, continent);

CREATE MATERIALIZED VIEW IF NOT EXISTS clicks_geo_daily_mv TO clicks_geo_daily AS
SELECT
    workspace_id,
    route_id,
    owner_id,
    toDate(created) AS date,
    country,
    continent,
    count() AS total_clicks,
    sum(is_unique) AS unique_clicks,
    uniqCombinedState(ip) AS unique_ips
FROM click_stream
WHERE country != '_unknown'
GROUP BY workspace_id, route_id, owner_id, date, country, continent;

-- Daily totals per device family and OS, for clicks with a known device.
CREATE TABLE IF NOT EXISTS clicks_device_daily (
    workspace_id String,
    route_id String,
    owner_id String,
    date Date,
    device_family LowCardinality(String),
    os_family LowCardinality(String),
    total_clicks SimpleAggregateFunction(sum, UInt64),
    unique_clicks SimpleAggregateFunction(sum, UInt64)
) ENGINE = AggregatingMergeTree
PARTITION BY toYYYYMM(date)
ORDER BY (workspace_id, route_id, owner_id, date, device_family, os_family);

CREATE MATERIALIZED VIEW IF NOT EXISTS clicks_device_daily_mv TO clicks_device_daily AS
SELECT
    workspace_id,
    route_id,
    owner_id,
    toDate(created) AS date,
    device_family,
    os_family,
    count() AS total_clicks,
    sum(is_unique) AS unique_clicks
FROM click_stream
WHERE device_family != '_unknown'
GROUP BY workspace_id, route_id, owner_id, date, device_family, os_family;

-- Daily totals per browser and version, for clicks with a known browser.
CREATE TABLE IF NOT EXISTS clicks_browser_daily (
    workspace_id String,
    route_id String,
    owner_id String,
    date Date,
    user_agent_family LowCardinality(String),
    user_agent_version String,
    total_clicks SimpleAggregateFunction(sum, UInt64),
    unique_clicks SimpleAggregateFunction(sum, UInt64)
) ENGINE = AggregatingMergeTree
PARTITION BY toYYYYMM(date)
ORDER BY (workspace_id, route_id, owner_id, date, user_agent_family, user_agent_version);

CREATE MATERIALIZED VIEW IF NOT EXISTS clicks_browser_daily_mv TO clicks_browser_daily AS
SELECT
    workspace_id,
    route_id,
    owner_id,
    toDate(created) AS date,
    user_agent_family,
    user_agent_version,
    count() AS total_clicks,
    sum(is_unique) AS unique_clicks
FROM click_stream
WHERE user_agent_family != '_unknown'
GROUP BY workspace_id, route_id, owner_id, date, user_agent_family, user_agent_version;

-- Daily totals per traffic source. A source is 'app:<slug>' for an in-app
-- browser, else the referrer host, else '_direct'. Only clicks whose source
-- was recorded land here: the not-recorded count of a period is its
-- clicks_daily total minus the total here.
CREATE TABLE IF NOT EXISTS clicks_sources_daily (
    workspace_id String,
    route_id String,
    owner_id String,
    date Date,
    source LowCardinality(String),
    total_clicks SimpleAggregateFunction(sum, UInt64),
    unique_clicks SimpleAggregateFunction(sum, UInt64),
    unique_ips AggregateFunction(uniqCombined, String)
) ENGINE = AggregatingMergeTree
PARTITION BY toYYYYMM(date)
ORDER BY (workspace_id, route_id, owner_id, date, source);

CREATE MATERIALIZED VIEW IF NOT EXISTS clicks_sources_daily_mv TO clicks_sources_daily AS
SELECT
    workspace_id,
    route_id,
    owner_id,
    toDate(created) AS date,
    multiIf(
        in_app NOT IN ('', '_unrecorded'), concat('app:', in_app),
        in_app = '_unrecorded' OR referrer_host = '_unrecorded', '_unrecorded',
        referrer_host = '', '_direct',
        referrer_host) AS source,
    count() AS total_clicks,
    sum(is_unique) AS unique_clicks,
    uniqCombinedState(ip) AS unique_ips
FROM click_stream
WHERE source != '_unrecorded'
GROUP BY workspace_id, route_id, owner_id, date, source;

-- Daily totals per variant of a conditional route. Clicks whose variant was
-- not recorded are left out. Clicks on routes without conditional routing
-- are kept under variant '' (one row per route and day), so that a route
-- that gains rules later does not count its earlier clicks as not recorded.
CREATE TABLE IF NOT EXISTS clicks_variants_daily (
    workspace_id String,
    route_id String,
    owner_id String,
    date Date,
    variant String,
    total_clicks SimpleAggregateFunction(sum, UInt64),
    unique_clicks SimpleAggregateFunction(sum, UInt64),
    unique_ips AggregateFunction(uniqCombined, String)
) ENGINE = AggregatingMergeTree
PARTITION BY toYYYYMM(date)
ORDER BY (workspace_id, route_id, owner_id, date, variant);

CREATE MATERIALIZED VIEW IF NOT EXISTS clicks_variants_daily_mv TO clicks_variants_daily AS
SELECT
    workspace_id,
    route_id,
    owner_id,
    toDate(created) AS date,
    variant,
    count() AS total_clicks,
    sum(is_unique) AS unique_clicks,
    uniqCombinedState(ip) AS unique_ips
FROM click_stream
WHERE variant != '_unrecorded'
GROUP BY workspace_id, route_id, owner_id, date, variant;

-- Daily trackable clicks per segment and variant, for conversion rates.
CREATE TABLE IF NOT EXISTS trackable_clicks_daily (
    workspace_id String,
    route_id String,
    date Date,
    country LowCardinality(String),
    device_family LowCardinality(String),
    os_family LowCardinality(String),
    user_agent_family LowCardinality(String),
    variant String,
    clicks SimpleAggregateFunction(sum, UInt64)
) ENGINE = AggregatingMergeTree
PARTITION BY toYYYYMM(date)
ORDER BY (workspace_id, route_id, date, country, device_family, os_family, user_agent_family, variant);

CREATE MATERIALIZED VIEW IF NOT EXISTS trackable_clicks_daily_mv TO trackable_clicks_daily AS
SELECT
    workspace_id,
    route_id,
    toDate(created) AS date,
    country,
    device_family,
    os_family,
    user_agent_family,
    variant,
    count() AS clicks
FROM click_stream
WHERE is_trackable = 1
GROUP BY workspace_id, route_id, date, country, device_family, os_family, user_agent_family, variant;
