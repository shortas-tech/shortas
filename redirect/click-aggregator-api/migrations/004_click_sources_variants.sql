-- Where each click came from, and which variant of a conditional route
-- served it. Additive only: new columns with defaults, new tables and views.
--
-- Values of the new columns:
--   referrer_host  the referring page's host, lower-case, without 'www.';
--                  '' when the click had no usable Referer (direct)
--   in_app         slug of the app whose in-app browser made the click, such
--                  as 'instagram'; '' when it was an ordinary browser
--   variant        id of the target route a conditional rule sent the click
--                  to; '_default' when a conditional route matched no rule;
--                  '' when the route has no conditional routing
--
-- All three default to '_unrecorded': clicks stored before this migration,
-- or by a service that does not know the field yet, read as not recorded,
-- never as direct or as no variant. Recorded data starts with the first
-- click that carries the field.

ALTER TABLE click_stream
    ADD COLUMN IF NOT EXISTS referrer_host LowCardinality(String) DEFAULT '_unrecorded',
    ADD COLUMN IF NOT EXISTS in_app LowCardinality(String) DEFAULT '_unrecorded',
    ADD COLUMN IF NOT EXISTS variant String DEFAULT '_unrecorded';

-- Copied from the click when a conversion is attributed.
ALTER TABLE conversion_events
    ADD COLUMN IF NOT EXISTS variant String DEFAULT '_unrecorded';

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

-- Daily trackable clicks per variant: the conversion-rate denominators of
-- each variant. A table of its own, because trackable_clicks_daily cannot
-- take a new sorting key column in place.
CREATE TABLE IF NOT EXISTS trackable_clicks_variant_daily (
    workspace_id String,
    route_id String,
    date Date,
    variant String,
    clicks SimpleAggregateFunction(sum, UInt64)
) ENGINE = AggregatingMergeTree
PARTITION BY toYYYYMM(date)
ORDER BY (workspace_id, route_id, date, variant);

CREATE MATERIALIZED VIEW IF NOT EXISTS trackable_clicks_variant_daily_mv TO trackable_clicks_variant_daily AS
SELECT
    workspace_id,
    route_id,
    toDate(created) AS date,
    variant,
    count() AS clicks
FROM click_stream
WHERE is_trackable = 1 AND variant NOT IN ('', '_unrecorded')
GROUP BY workspace_id, route_id, date, variant;

-- conversion_refunds from 003, with the original conversion's variant.
-- Replaces 003's view, which runs first on every apply.
CREATE OR REPLACE VIEW conversion_refunds AS
SELECT
    r.*,
    o.original_id AS original_id,
    o.original_occurred_at AS original_occurred_at,
    o.original_click_at AS original_click_at,
    o.original_status AS original_status,
    o.original_source AS original_source,
    o.original_route_id AS original_route_id,
    o.original_country AS original_country,
    o.original_device_family AS original_device_family,
    o.original_os_family AS original_os_family,
    o.original_user_agent_family AS original_user_agent_family,
    o.original_variant AS original_variant,
    if(o.original_id != '' AND o.original_currency = r.currency,
        least(toDecimal128(r.value, 4),
            greatest(toDecimal128(0, 4), toDecimal128(o.original_value, 4) - r.refunded_before)),
        toDecimal128(0, 4)) AS applied,
    multiIf(o.original_id = '', 'original_not_found',
        o.original_currency != r.currency, 'currency_mismatch',
        applied < r.value, 'exceeds_original',
        '') AS invalid_reason
FROM (
    SELECT
        id, refund_id, external_id, test, source, currency, occurred_at, received_at,
        ifNull(value, 0) AS value,
        toDecimal128(sum(ifNull(value, 0)) OVER (
            PARTITION BY external_id, test, currency
            ORDER BY received_at, id
            ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW
        ), 4) - ifNull(value, 0) AS refunded_before
    FROM conversion_events FINAL
    WHERE workspace_id = {workspace_id:String}
        AND conversion_id = {conversion_id:String}
        AND kind = 'refund'
) AS r
LEFT JOIN (
    SELECT
        external_id,
        test,
        argMin(id, k) AS original_id,
        argMin(currency, k) AS original_currency,
        argMin(ifNull(value, 0), k) AS original_value,
        argMin(occurred_at, k) AS original_occurred_at,
        argMin(click_at, k) AS original_click_at,
        argMin(status, k) AS original_status,
        argMin(source, k) AS original_source,
        argMin(route_id, k) AS original_route_id,
        argMin(country, k) AS original_country,
        argMin(device_family, k) AS original_device_family,
        argMin(os_family, k) AS original_os_family,
        argMin(user_agent_family, k) AS original_user_agent_family,
        argMin(variant, k) AS original_variant
    FROM (
        SELECT *, (received_at, id) AS k
        FROM conversion_events FINAL
        WHERE workspace_id = {workspace_id:String}
            AND conversion_id = {conversion_id:String}
            AND kind = 'event' AND is_final = 1 AND external_id != ''
    )
    GROUP BY external_id, test
) AS o ON o.external_id = r.external_id AND o.test = r.test;
