# click-tracker

Consumes raw clicks from `hit-stream-main` and enriches each one with the visitor's country and city ([OpenGeoIP](https://github.com/opengeoip/databases)), parsed user agent, and a Redis-backed session. It publishes the result to `click-aggs-main`. See [Architecture → Click path](../../docs/develop/architecture.md#click-path).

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
| `event_stream` | Which streams it reads and publishes to: `nats`, `kinesis` or `fluvio` |
| `fluvio.hit_stream`, `fluvio.click_aggs` | Input and output topics on Fluvio |
| `pipeline` | Parallelism |
| `geo_ip` | Geolocation database path, a MaxMind DB file. A country-only database works, without cities. See [Contributing → Geolocation databases](../../docs/develop/contributing.md#geolocation-databases) |
| `uaparser` | Regex file from the `redirect/data/ua-parser` submodule |
| `redis` | Session store |
