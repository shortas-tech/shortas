# Design

## Context

See proposal.md for motivation. What shapes the approach:

- The API queues a `CheckRouteSafety` outbox message, and the outbox processor calls `POST /v1/routes` on the verifier with the route's current main destination. The verifier stores routes in its own collection (MongoDB, or DynamoDB on AWS) and checks up to 100 due routes every 5 minutes.
- The verifier's API and storage already take a list of destinations. Only the API limits it to one.
- Saving a registration resets the verifier's own status to `Active` and makes the route due. The API's status isn't touched.
- `gglsbl-rest` runs its first list update before it starts serving, but starts serving even if that update fails. A lookup against empty lists then returns 404, the same answer as for a safe URL.
- `gglsbl-rest` stores its lists in `/home/gglsbl/db`. The compose files mount a volume at `/var/lib/gglsbl`, which it doesn't use. The health check calls `/status` with `curl`; the service's path is `/gglsbl/v1/status`, and its Dockerfile doesn't install `curl`.
- Outbox messages are tried 3 times by default, with delays of a few seconds. Some message types already use `max_retries = i32::MAX`, with the delay capped at 256 seconds.

## Goals / Non-Goals

**Goals:**
- No path on which a failure is stored as a pass.
- Recovery without manual steps: once the cause is fixed, everything that was missed gets checked.
- Keep the Safe Browsing client replaceable, so a later move to Web Risk changes only that client and the container.

**Non-Goals:**
- A general interface for several threat sources.
- Faster first checks, or holding back new routes.
- Alerting beyond the error log.

## Decisions

### 1. Lookups have three outcomes
Replace the client's "safe unless proven otherwise" result with `Safe`, `Unsafe(threats)` and an error. Only a 404, or a 200 with no matches, is `Safe`. Connection errors, timeouts, other status codes and unreadable bodies are errors.

For a route, the worker looks at every destination: any `Unsafe` blocks it, otherwise any error makes the check incomplete, otherwise it passes. An error therefore doesn't stop the remaining lookups.

*Alternative considered:* keep returning "safe" with a flag. Rejected because callers could ignore the flag, which is how the current bug stays hidden.

### 2. A test lookup decides whether a round runs
Before each round with due routes, and before a check requested by hand, look up a known test URL. Continue only if it comes back `Unsafe`. Otherwise log an error and leave all routes as they are, so they stay due.

The URL is a setting, `safe_browsing.self_test_url`, defaulting to `http://testsafebrowsing.appspot.com/apiv4/ANY_PLATFORM/MALWARE/URL/`, which the `gglsbl-rest` documentation uses as a guaranteed match.

*Alternative considered:* read the age and size of the lists from the status endpoint. Rejected because it shows that a file exists, not that lookups work, and it ties the worker to `gglsbl-rest`. The test lookup also works with Web Risk.

### 3. Incomplete checks get a short retry time
Add `worker.retry_interval_minutes`, default 5. After an incomplete check, set only the next check time to now plus this interval, and leave the last check time alone, because no check was completed. Moving the next check time keeps failing routes from filling every batch, since batches are ordered by it.

With a 5-minute round, a retry happens 5 to 10 minutes after the failure, within the limit in the spec.

### 4. The API sends all web destinations
Add a function on `Route` that returns its distinct `http` and `https` destinations, from `dest` and from each condition of a `Conditional` policy. It is used to:
- decide whether an update changed any destination, by comparing the sets before and after;
- build the registration when the outbox message is processed.

Queue a check on create and bulk create when the set isn't empty, on update when the set changed, and on every bulk update, as today. Registering always uses the route's current state, so repeated or reordered messages are harmless.

If the set is empty when the message is processed, remove the route from the verifier instead of skipping it. Otherwise it would keep checking old destinations.

Filtering by scheme belongs in the API because it knows the route. The verifier also skips anything that isn't `http` or `https`, for records stored before this change.

### 5. Registration and removal retry without limit
Set `max_retries = i32::MAX` on `CheckRouteSafety` and `DeleteRouteSafetyCheck`, as other messages do. `CheckRouteSafety` for a route that no longer exists must now count as done. Today it is an error, which would be retried forever.

A message that was being processed when the API restarted stays in `Processing` and is never picked up again. At startup the API already requeues such conversion messages; include these two types, which are also safe to repeat.

### 6. A migration queues existing routes
Add a migration that inserts one `CheckRouteSafety` message, with unlimited retries, for every route with a main destination or a `Conditional` policy. Routes that turn out to have no web destination are handled by decision 4. It also deletes `CheckRouteSafety` messages in `Failed` state, since the new ones replace them.

The processor handles up to 100 messages every 5 seconds. The verifier then checks up to 100 routes every 5 minutes, about 28,800 a day.

*Alternative considered:* documenting a manual SQL statement. Rejected because self-hosters would miss it, and their old routes would stay unchecked without any sign of it.

### 7. Container fixes
In all three compose files:
- Mount a **new** volume, `safe_browsing_db`, at `/home/gglsbl/db`. A new volume takes its ownership from the image's directory, so the service's non-root user can write to it. The old volume may belong to root.
- Check health with a tool the image has, BusyBox `wget`, against `http://127.0.0.1:5000/gglsbl/v1/status`. Keep the 10-minute start period for the first download. Use `127.0.0.1` rather than `localhost`: in this image `localhost` resolves to IPv6, where the service doesn't listen.

The health check shows that the service answers. Whether the lists work is up to the test lookup.

## Risks / Trade-offs

- [Safe Browsing stays broken and unsafe links stay live] → The same happens today, but silently. Now each round logs an error at a level production keeps, and all missed routes are checked after recovery.
- [Blocking new links until checked would be safer] → Left out on purpose; see proposal.md. A new unsafe link can work for up to about 10 minutes.
- [AWS setups have no Safe Browsing service] → Their routes stop being marked as safe, and each round logs an error. This shows a gap that already exists. Noted in the verifier's README.
- [Local development without an API key logs an error every 5 minutes] → Accepted, and the README explains it.
- [Queueing a check can fail when the route itself was saved] → The outbox insert is still separate from the route's transaction. Log that failure as an error instead of ignoring it. Making it atomic is a larger change to how routes are saved.
- [A large installation takes days to work through existing routes] → New and changed routes come first, because they have no check time yet, though existing routes queued by the migration share that place until they are checked once. `batch_size` can be raised for the first days.
- [Google's terms] → The free API isn't for commercial use. Shortas must move to Web Risk before it takes real payments.

## Migration Plan

1. Make sure `APP__ROUTE_VERIFIER__BASE_URL` is set for the API (pull request #4) and `GSB_API_KEY` is valid.
2. Deploy `safe-browsing` and wait until its first download finishes. On the four-node setup this is the data node.
3. Deploy `route-verifier`. If the lists aren't ready yet, it waits.
4. Deploy `api` last. Its migration queues all existing routes.
5. Check with a route to a Google test URL, then remove the old `safe_browsing_data` volume by hand.

**Rollback:** go back to the previous images and compose files. The verifier's stored data keeps its format. Queued messages are still understood by the old API, though it registers only the main destination.
