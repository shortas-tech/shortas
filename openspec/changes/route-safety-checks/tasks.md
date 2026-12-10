# Tasks

## 1. Safe Browsing container

- [x] 1.1 In `infra/hetzner-budget/docker-compose.yml`, `infra/hetzner/docker-compose.data.yml` and `redirect/docker-compose.yml`, mount a new `safe_browsing_db` volume at `/home/gglsbl/db` and change the health check to `wget` against `/gglsbl/v1/status` (design decision 7); verify that `docker compose config` is valid for all three
- [x] 1.2 Run the local `safe-browsing` service with a valid key; verify that its container becomes healthy, and that after `docker compose up -d --force-recreate safe-browsing` the list file is still there and the service doesn't download the lists in full
- [x] 1.3 Run the service with an invalid key and empty lists and note what a lookup of the test URL returns; verify that it isn't a match, so the test lookup catches this case
- [x] 1.4 Update the Safe Browsing section of `infra/hetzner-budget/README.md` with the lookup command run from the `route-verifier` container and what each result means; verify that the command works as written against the local stack

## 2. Route verifier

- [x] 2.1 Change the Safe Browsing client to return safe, unsafe or an error (design decision 1), and skip destinations that aren't `http` or `https`; verify with `wiremock` tests for 404, 200 with and without matches, 500, a timeout, a refused connection and an unreadable body
- [x] 2.2 Add the route-level rule (unsafe wins, then incomplete, then passed); verify with unit tests that an error on the first destination and a threat on the second gives unsafe, and that an app link is skipped
- [x] 2.3 Add `safe_browsing.self_test_url` with its default and a client method that confirms the test URL is flagged; verify with tests for flagged, not found and error
- [x] 2.4 Run the test lookup before each round with due routes, and skip the round with an error log when it fails; verify with a worker test that no route's status or check times change
- [x] 2.5 Add `worker.retry_interval_minutes` (default 5) and, after an incomplete check, set only the next check time, in both the MongoDB and DynamoDB stores; verify with worker tests that the last check time stays the same and that other due routes are still checked
- [x] 2.6 Make `POST /v1/routes/{id}/verify` run the test lookup and return 503 when it isn't ready or the check is incomplete; verify with endpoint tests for not ready, incomplete, unsafe and safe
- [x] 2.7 Update `workers/route-verifier/README.md` and the config files with the new settings, the test lookup, what its error means, and that AWS has no Safe Browsing service; verify that the settings tests load every config file

## 3. API

- [x] 3.1 Add a function on `Route` that returns its distinct `http` and `https` destinations, main and conditional; verify with unit tests for basic, conditional, no main destination, duplicates and app links
- [x] 3.2 Use it in `route_service.rs` to queue checks on create, update, bulk create and bulk update, and log an error when queueing fails; verify with service tests that changing only a condition's destination queues a check, and that changing only its rule doesn't
- [x] 3.3 Make the outbox processor register all destinations, remove the route from the verifier when it has none, and treat a missing route as done; verify with tests against a mock verifier for each case
- [x] 3.4 Give `CheckRouteSafety` and `DeleteRouteSafetyCheck` unlimited retries; verify with a unit test on both messages
- [x] 3.5 Add the migration from design decision 6; verify on a database with basic, conditional and destination-less routes and a failed message that it queues the right routes, removes the failed message, and changes no route's status
- [x] 3.6 Update the Route Verifier row in `docs/architecture/index.md` to say that all web destinations are checked and that checks wait when the threat lists aren't ready; verify that the docs site still builds

## 4. Integration checks

- [ ] 4.1 On the local stack, create one route to a Google test URL and one with a safe main destination and a test URL in a condition; verify that both are blocked within 10 minutes, in the dashboard and when visiting the links
- [x] 4.2 Stop `route-verifier`, create a route to a test URL, wait 5 minutes and start it again; verify that the route is registered and blocked without any manual step
- [x] 4.3 Stop `safe-browsing` and create a route to a test URL; verify that the verifier logs that Safe Browsing isn't ready and the route isn't recorded as passed, then start the service and verify that the route gets blocked
- [x] 4.4 Run `make test` and `openspec validate route-safety-checks --strict`; verify that both pass

## Workflow follow-up

- Deploy in the order given in design.md: `safe-browsing`, then `route-verifier`, then `api`.
- Open a separate change for moving to Web Risk before real payments are switched on.
- Archive this change after it is merged and deployed.
