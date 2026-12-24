# click-tracker

Consumes raw clicks from `hit-stream-main` and enriches each one with the visitor's country and city ([OpenGeoIP](https://github.com/opengeoip/databases)), parsed user agent, and a Redis-backed session. It publishes the result to `click-aggs-main`. See [Architecture → Click path](https://shortas.work/architecture/#click-path).

## Run

```bash
make geo-data               # once: downloads the geolocation databases
make build-click-tracker
make test-click-tracker
```

It has no HTTP port.

## Config

| Section | Purpose |
|---|---|
| `fluvio.hit_stream`, `fluvio.click_aggs` | Input and output topics (`kafka.*` is an alternative) |
| `pipeline` | Parallelism |
| `geo_ip` | Geolocation database path, a MaxMind DB file. A country-only database works, without cities. See [Development → Geolocation databases](https://shortas.work/development/#geolocation-databases) |
| `uaparser` | Regex file from the `redirect/data/ua-parser` submodule |
| `redis` | Session store |
