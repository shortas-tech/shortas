-- Keeps the daily country totals by country only.
--
-- Clicks now carry a city in click_stream.location. The view copied it into
-- clicks_geo_daily, which would split each country into one row per city.
-- Cities are kept in the raw click stream only; here the location is always
-- '_unknown', as it was before cities were recorded.

ALTER TABLE clicks_geo_daily_mv MODIFY QUERY
SELECT
    workspace_id,
    route_id,
    owner_id,
    toDate(created) AS date,
    country,
    continent,
    '_unknown' AS location,
    count() AS total_clicks,
    sum(is_unique) AS unique_clicks,
    uniqCombinedState(ip) AS unique_ips
FROM click_stream
WHERE country != '_unknown'
GROUP BY workspace_id, route_id, owner_id, date, country, continent;
