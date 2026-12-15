-- Raw clicks, one row per redirect.
--
-- Sorted by workspace, route and time: every stats and list query filters
-- by workspace or route and a period. Conversion attribution looks clicks up
-- by id, which the bloom filter index keeps cheap.
--
-- Data older than 30 days moves to the 'cold' volume (S3 on Hetzner, a
-- second local directory elsewhere) and is deleted after 13 months. The
-- aggregate tables in 002 keep their totals after that.

CREATE TABLE IF NOT EXISTS click_stream (
    id String,
    owner_id String,
    creator_id String,
    route_id String,
    workspace_id String,
    created DateTime64(3) CODEC(Delta, ZSTD(1)),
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
    session_first DateTime64(3) DEFAULT toDateTime64(0, 3) CODEC(Delta, ZSTD(1)),
    session_clicks UInt64 DEFAULT 0,
    is_unique UInt8,
    is_bot UInt8,
    -- The destination was given a click ID, so a conversion can follow
    is_trackable UInt8 DEFAULT 0,
    INDEX idx_id id TYPE bloom_filter(0.001) GRANULARITY 1
) ENGINE = MergeTree
PARTITION BY toYYYYMM(created)
ORDER BY (workspace_id, route_id, created)
TTL toDateTime(created) + INTERVAL 30 DAY TO VOLUME 'cold',
    toDateTime(created) + INTERVAL 13 MONTH DELETE
SETTINGS storage_policy = 'tiered', ttl_only_drop_parts = 1;
