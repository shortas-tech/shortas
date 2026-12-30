-- Raw clicks, one row per redirect.
--
-- Sorted by workspace and time, so the newest clicks of a workspace are found
-- without reading the others. Conversion attribution looks clicks up by id,
-- and the list of one route by route_id: bloom filter indexes serve both.
-- Neighbouring rows have different routes and people here, so their IDs are
-- compressed with ZSTD.
--
-- Clicks older than 30 days move to the 'cold' volume (S3 on Hetzner, a
-- second local directory elsewhere). Clicks are deleted after 6 months, a
-- whole part at a time: with weekly partitions that is at most about a week
-- later. The privacy policy promises both. The summary tables in 002 keep
-- their totals.
--
-- Where a click came from, and which variant of a conditional route served it:
--   referrer_host  the referring page's host, lower-case, without 'www.';
--                  '' when the click had no usable Referer (direct)
--   in_app         slug of the app whose in-app browser made the click, such
--                  as 'instagram'; '' when it was an ordinary browser
--   variant        id of the target route a conditional rule sent the click
--                  to; '_default' when a conditional route matched no rule;
--                  '' when the route has no conditional routing
-- '_unrecorded' is a click from a service that did not send the field. It is
-- never read as direct or as no variant.

CREATE TABLE IF NOT EXISTS click_stream (
    id String,
    owner_id String CODEC(ZSTD(1)),
    creator_id String CODEC(ZSTD(1)),
    route_id String CODEC(ZSTD(1)),
    workspace_id String,
    created DateTime64(3, 'UTC') CODEC(Delta, ZSTD(1)),
    dest String CODEC(ZSTD(3)),
    ip String,
    continent LowCardinality(String) DEFAULT '_unknown',
    country LowCardinality(String) DEFAULT '_unknown',
    location String DEFAULT '_unknown' CODEC(ZSTD(3)),
    os_family LowCardinality(String) DEFAULT '_unknown',
    os_version String DEFAULT '_unknown' CODEC(ZSTD(3)),
    user_agent_family LowCardinality(String) DEFAULT '_unknown',
    user_agent_version String DEFAULT '_unknown' CODEC(ZSTD(3)),
    device_brand LowCardinality(String) DEFAULT '_unknown',
    device_family LowCardinality(String) DEFAULT '_unknown',
    device_model String DEFAULT '_unknown' CODEC(ZSTD(3)),
    -- The epoch when the click has no session
    session_first DateTime64(3, 'UTC') DEFAULT toDateTime64(0, 3, 'UTC') CODEC(Delta, ZSTD(1)),
    session_clicks UInt64 DEFAULT 0,
    is_unique UInt8,
    is_bot UInt8,
    -- The destination was given a click ID, so a conversion can follow
    is_trackable UInt8 DEFAULT 0,
    referrer_host LowCardinality(String) DEFAULT '_unrecorded',
    in_app LowCardinality(String) DEFAULT '_unrecorded',
    variant String DEFAULT '_unrecorded' CODEC(ZSTD(1)),
    INDEX idx_id id TYPE bloom_filter(0.001) GRANULARITY 1,
    INDEX idx_route route_id TYPE bloom_filter(0.01) GRANULARITY 1
) ENGINE = MergeTree
PARTITION BY toMonday(created)
ORDER BY (workspace_id, created)
TTL toDateTime(created) + INTERVAL 30 DAY TO VOLUME 'cold',
    toDateTime(created) + INTERVAL 6 MONTH DELETE
SETTINGS storage_policy = 'tiered', ttl_only_drop_parts = 1;
