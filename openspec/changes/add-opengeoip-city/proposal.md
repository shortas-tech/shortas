# Proposal

## Why

The Clickstream has a place for a click's city, and the raw click table has a `location` column for it, but the tracker only looks up a country, so every click reads "Unknown". Country lookups, in the router and the tracker, use a GeoLite2 file from May 2024. OpenGeoIP publishes free country and city databases, rebuilt daily, in the format both services already read.

## What Changes

- Click Router looks visitors up in the OpenGeoIP Country database instead of GeoLite2.
- Click Tracker looks them up in the OpenGeoIP City database, and records the city, when known, in the existing `location` column of the raw click stream.
- Both databases are pinned to one release and shipped inside the services' images. Builds take them from our own copies, because OpenGeoIP deletes all but its 30 newest releases.
- `make geo-data` downloads the same files for running the services from source.
- Country statistics stay as they are: per country, whatever cities the clicks carry. The APIs do not change.

Expect few cities. OpenGeoIP knows a city only where the network's operator publishes one: 5.8% of addresses with a known country, in a sample of 1M IPv4 addresses of the 2026.12.23 release. Other clicks keep showing "Unknown" as their city.

Not included: city-based routing or statistics, continents, regions, coordinates, filling in past clicks, automatic database updates, and dashboard changes.

## Capabilities

### New Capabilities

- `click-geolocation`: how a visitor's country and city are determined for routing and for the recorded click, and what happens when they are not known.

### Modified Capabilities

- `click-analytics`: the geographic breakdown is by country, and cities do not affect it.

## Impact

- **Click Router** (`redirect/click-router`): configuration, Dockerfile, and the error for a missing database. Its image grows by about 14 MB.
- **Click Tracker** (`redirect/click-tracker`): location detector, pipeline context, stream item, configuration, Dockerfile, benchmarks, README. Its image grows by about 40 MB.
- **ClickHouse**: one migration that keeps cities out of the daily country totals. No table changes.
- **Unchanged**: `click-aggregator`, `click-aggregator-api` code, `api`, the MCP server, the dashboard and the stream format.
- **Build**: `Makefile`, `.dockerignore`, `redirect/data/geo-ip/.gitignore`, and two new images in our container registry.
- **Dependency**: OpenGeoIP, a project started in October 2026. Its data comes from sources with their own terms, which it asks users to check before redistributing.
