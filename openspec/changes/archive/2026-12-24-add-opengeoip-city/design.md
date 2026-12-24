# Design

## Context

- Both services read an MMDB file with `maxminddb` 0.26 and take only a country code from it. The raw stream item, `click_stream`, the aggregator, the APIs and the Clickstream page already carry `location`; only the tracker never sets it. The aggregator stores a missing one as `_unknown`.
- `clicks_geo_daily_mv` copies `location` from `click_stream` into the daily geographic totals, and the statistics query returns at most 100 rows, one per country and location. With cities, small countries would drop out and large ones be undercounted.
- `apply_migrations.sh` runs every migration on every deploy, so each must be safe to repeat.
- Checked on the 2026.12.23 files: `maxminddb` 0.26 reads both without errors, both give the same country for 1M addresses, and the city file's build attestation verifies. Names are in English only.
- OpenGeoIP's workflow keeps 30 releases, of both files and images, and deletes older ones.
- The product is not live, so no traffic or data needs protecting during the switch. The repository is public.

## Goals / Non-Goals

**Goals:**
- One lookup per click in each service, as today.
- A build of any commit keeps working and always contains the same databases.
- No change in any API.

**Non-Goals:**
- Reloading a database without a restart.
- Statistics by city. They would need their own table and query.

## Decisions

### Router: change the file only
Its detector already reads the OpenGeoIP Country file. Only the paths, the image and the startup error change. The router keeps the smaller country file (14 MB, not 40 MB) because it routes by country only.

### Tracker: one lookup returning country and city
`LocationDetector::detect_country` becomes `detect(&IpAddr) -> Option<Location>`. The existing, unused `Location` struct gains `city` beside `country`, and the context holds `client_location` in place of `client_country`. The record is read as `geoip2::City`, and a separate pure function maps it to `Location`, so partial records are unit-tested without a database file. An empty country code becomes unknown.

*Alternative:* two lookups, for country and city. They cost twice as much for the same answer.

### `location` holds the city name alone
`Berlin`, not `Berlin, DE`: country has its own column, and the dashboard cuts at the first comma. The name is trimmed. City names come from network operators, so they are untrusted text; they are only stored through typed inserts and shown through React, which escapes them.

### Keep cities out of the daily totals at the view
A new migration, `005_geo_by_country.sql`, changes the view with `ALTER TABLE clicks_geo_daily_mv MODIFY QUERY`, so that it writes `_unknown` as the location and no longer groups by it. The table, the statistics query and its response stay exactly as they are today, with one row per country. The statement can be repeated safely.

*Alternatives:*
- Group by country in the statistics query: changes the API service, and the daily table still grows with every city.
- Edit `002_click_views.sql`: `IF NOT EXISTS` would leave existing development databases on the old view.

### Use our own copies of the database images
Each Dockerfile takes its file by version and digest:

```dockerfile
ARG GEOIP_PREFIX=ghcr.io/shortas-tech/shortas/opengeoip-
ARG GEOIP_VERSION=2026.12.23@sha256:722fd8b2617db251e038171f0b3206ab39066d9314c37369756f6233761907a8
FROM ${GEOIP_PREFIX}city:${GEOIP_VERSION} AS geoip
```

The router takes `country` with digest `sha256:9d9c7eb14395600754b13474f811cbe3366d2fc78a3079d81cabac2c144cec2d`. Setting `GEOIP_PREFIX=ghcr.io/opengeoip/databases/` builds from OpenGeoIP's own images, to try a release before copying it.

`make geo-mirror` copies the pinned images to our registry with `docker buildx imagetools create`, which keeps the digests. `make geo-data` extracts the files from the same images into `redirect/data/geo-ip/`. Both read the pins from the Dockerfiles and stop if the two versions differ.

*Alternatives:*
- Pin OpenGeoIP's images directly: builds would fail once the version is about 30 releases old.
- Use `latest`: builds would not be repeatable, and a bad release would reach production unnoticed.
- Commit the files: over 50 MB of git history for every update.

### Keep GeoLite2 as the way back, for now
It stays in `redirect/data/`, which both images copy. `APP__GEO_IP__MMDB=./data/geo-ip/GeoLite2-Country.mmdb` and a restart switch a service back; the tracker then records no cities. `.dockerignore` excludes locally downloaded OpenGeoIP files, so they cannot enter an image by accident.

## Risks / Trade-offs

- [Few clicks get a city] → Stated in the proposal. Another GeoLite2-style city file needs only a new path.
- [A wrong country sends a visitor to the wrong destination. OpenGeoIP measures about 99% right for access networks, and 91% IPv4 and 85% IPv6 for hosting] → The weak part is mostly bots and VPNs. The router can be switched back by one setting.
- [Our copies, and service images containing them, redistribute the data, whose licence is not stated] → The maintainer reviews the sources' terms before the copies are published (task 1.1).
- [OpenGeoIP is new and may stop] → Our copies keep working, and GeoLite2 is one setting away.
- [The databases age] → Updating is a change of the two pins after `make geo-mirror`, documented in the README.

## Migration Plan

1. Publish our copies of the images and let the repository's workflows read them. Builds fail until this is done.
2. Deploy everything together. Migrations run before the services start, so no city reaches the daily totals.

Rollback: set `APP__GEO_IP__MMDB` as above and restart. The migration can stay.
