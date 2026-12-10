# route-verifier

Periodically checks route destinations against a local Google Safe Browsing mirror (`gglsbl-rest`) and blocks routes that point somewhere unsafe. See [Architecture → Background workers](https://shortas.work/architecture/#background-workers).

## How it works

Every `check_interval_seconds` the worker takes a batch of routes that are due for a check from MongoDB, checks all their web destinations (main and conditional), and updates their status. One unsafe destination blocks the whole route. App links such as `myapp://` can't be looked up and are skipped. Active routes are re-checked every 24 hours and blocked routes every hour. A blocked route that later comes back clean stays blocked until someone unblocks it by hand.

A check that can't be completed never counts as a pass:

- **Safe Browsing isn't ready.** Before each batch, the worker looks up a URL that is always on the threat list (`self_test_url`). If that isn't reported as a threat, it logs `Safe Browsing isn't ready` and checks nothing. With an invalid API key or empty lists, `gglsbl-rest` answers "not found" for every URL, which otherwise looks the same as "safe". The routes stay due and are checked once it works.
- **A lookup fails.** The route keeps its status and is checked again after `retry_interval_minutes`.

To check one route now, call `POST /v1/routes/{id}/verify`. It returns 503 when the check can't be completed.

The AWS setups in `infra/aws` don't run a Safe Browsing service, so there the worker logs the error above and checks nothing.

Each status change is published to the `route.status.changed` fanout exchange:

```json
{
  "route_id": "uuid", "link": "example.com/abc",
  "owner_id": "uuid", "workspace_id": "uuid",
  "previous_status": "Active", "new_status": "Blocked",
  "blocked_reason": "Safe Browsing: MALWARE",
  "threat_type": "MALWARE", "threat_url": "https://…",
  "checked_at": 1709913600000, "next_check_at": 1709917200000
}
```

## Run

```bash
cp .env.example .env     # set GSB_API_KEY, also used by the safe-browsing container
make build-route-verifier
make test-route-verifier
```

Its health endpoint is on port 5831. Without a valid `GSB_API_KEY` it runs, but logs an error every round and checks nothing.

## Config

| Section | Purpose |
|---|---|
| `worker` | `check_interval_seconds`, `batch_size`, `recheck_interval_hours`, `blocked_recheck_interval_hours`, `retry_interval_minutes` |
| `safe_browsing` | `gglsbl-rest` URL and timeout, `self_test_url` |
| `mongodb` / `aws.dynamo` | Routes to verify |
| `rabbitmq` | Status-change exchange |
