# Tasks

## 1. Databases

- [x] 1.1 The maintainer reviews the terms of OpenGeoIP's sources and approves publishing copies of the country and city images. Verify that the decision is noted in this file before 1.3 runs. Decision: approved by the maintainer on 2026-12-24.
- [x] 1.2 Add the pinned image to both Dockerfiles, copying the file to `data/geo-ip/` in the runtime stage. Exclude `opengeoip-*.mmdb` in `.dockerignore` and `redirect/data/geo-ip/.gitignore`. Add `make geo-data`. Verify, using a temporary local registry or override in place of our copies, that each image holds only its own OpenGeoIP file, with the SHA-256 of the release, and that git ignores the downloaded files.
- [ ] 1.3 Add `make geo-mirror` and, once 1.1 is approved, run it. Verify that our images have the pinned digests and that both services build with the default arguments, locally and with the workflow's token.

## 2. Click Router

- [x] 2.1 Point all six configuration files at `opengeoip-country.mmdb`, and make a missing or unreadable file stop the router with an error naming its path. Verify with a test for a missing file, and by requesting a link with a country rule from a matching, a non-matching and a private address.

## 3. Click Tracker

- [x] 3.1 Extend `Location` with the city, change the detector to one lookup and add the mapping function. Verify with unit tests for a full record, country only, city without country, empty country code, blank city name and an empty record.
- [x] 3.2 Carry the location through the context and set country and location on the stream item, including the debug trace. Update both benchmarks. Verify with tests for a known, partly known and unknown place, and with `cargo bench --no-run -p click-tracker`.
- [x] 3.3 Point the four configuration files at `opengeoip-city.mmdb`, and make a missing or unreadable file stop the tracker with an error naming its path. Verify with a test for a missing file, and by starting it with GeoLite2 set: it records countries and no cities.
- [x] 3.4 Document the source, `make geo-data`, updating the pins and rollback in the tracker's README, and update `docs/architecture/index.md` and `docs/development/index.md`. Verify by following them from a clean checkout.

## 4. Country totals

- [x] 4.1 Add migration `005_geo_by_country.sql`. Verify by applying all migrations twice, to an empty database and to one with the old view.
- [x] 4.2 Add ClickHouse tests for several cities in one country, 150 cities beside a small country, and one IP address in two cities. Verify that they fail without the migration and pass with it, and that `click-aggregator-api` and `api` need no code changes.

## 5. Whole path

- [x] 5.1 In the local stack, send clicks from an address with a city, one with only a country, and a private one. Verify the stored country and location, the Clickstream rows, and that Top Countries lists each country once.
- [x] 5.2 Run `make test`, the ignored ClickHouse tests and `make clippy`. Verify that there are no new failures or warnings.
