# Tasks

## 1. Preview fields in the API

- [x] 1.1 Add a migration in `api/migrations/` adding nullable `og_title`, `og_description` and `og_image_url` text columns to `route_properties`; verify it applies cleanly on a fresh database and on one with existing routes (existing rows read back with all three as NULL)
- [x] 1.2 Add the three `Option<String>` fields to the API `RouteProperties` entity and route DTOs (`#[serde(default)]`, camelCase `ogTitle`, `ogDescription`, `ogImageUrl`), and read and write them in every `route_repo.rs` insert, update and select; extend the existing DTO round-trip test and add a repository test that saves and reloads all three
- [x] 1.3 Add `check_preview` next to `check_destinations` in `route_service.rs`, called on create and update: with `opengraph` on, a non-blank trimmed title is required; whenever present, title ≤ 200 chars, description ≤ 500 chars, image URL an absolute `https` URL ≤ 2048 chars; each error names its field. Add unit tests for every scenario under "Title required while OpenGraph is on" and "Preview field limits", plus a test that turning `opengraph` off keeps the stored fields

## 2. Fields reach the router

- [x] 2.1 Add the three fields (`Option<String>`, `#[serde(default)]`) to `shortas-common`'s `RouteProperties`, and carry them through the API's click-router HTTP client; verify the existing contract tests still pass and a new one serializes and deserializes them
- [x] 2.2 Add them to `click-router-api`'s model, `route_dto.rs`, `contracts.rs` and the Dynamo store; extend the `contracts.rs` round-trip test and the Dynamo store test to include them, and add a test that a stored item without them still deserializes
- [x] 2.3 Add them to the router's `model/route.rs` `RouteProperties` and the Dynamo `routes_store.rs` mapping; extend the existing serialization test in `model/route.rs` with and without the fields
- [x] 2.4 Add them to `route-icon-worker`'s `RoutePropertiesDto` in `messages.rs`; verify that a `RouteChangedMessage` with and without the fields deserializes (new unit test)

## 3. Preview page in the router

- [x] 3.1 Implement the preview-crawler check in `core/bot.rs` with the token list from design.md, matched case-insensitively against the raw user agent; add a test per token with a real-world user agent (including WhatsApp, SkypeUriPreview and the iMessage UA) and negative tests for desktop Chrome, iOS Safari and Googlebot
- [x] 3.2 Add `FlowRouterResult::Html(String, StatusCode)` and answer it in `main.rs` with `Content-Type: text/html; charset=utf-8`, `Cache-Control: public, max-age=300` and `X-Robots-Tag: noindex`; add a test that checks the status, body and all three headers
- [x] 3.3 Implement the page builder in `core/modules/open_graph.rs`: one HTML escape function and a fixed template with `og:*`, `twitter:*`, `<title>` and a plain link to the destination, leaving out tags for blank optional fields and choosing `summary_large_image` or `summary`; unit-test the escape function and the markup title from the "Preview values are shown as text" scenario, and that a route without an image has no image tags
- [x] 3.4 Implement `OpenGraphModule` (Start: set `is_open_graph` when the route is active, `opengraph` is on, the title is non-blank and the UA is a preview crawler; Register: jump to BuildResult and `Break`; BuildResult: set the `Html` result and `Break`), add it to `FlowModules`, and register it in `app.rs` between NotFound and RedirectOnly; verify with `flow_router_tests.rs` cases: crawler gets 200 HTML with `og:url` equal to the short link, a browser gets the redirect, a crawler gets the redirect when OpenGraph is off, and a conditional route's page is built from the main route
- [x] 3.5 Add flow tests that a preview hit registers no click (the hit registrar receives nothing) while a browser hit on the same route still registers one
- [x] 3.6 Add flow tests that a crawler gets the same response as a browser for a blocked route, an unknown link, a route suspended by its plan and an inactive route; if suspended or inactive routes are not already stopped before the module runs, make the module check for them and record the finding in design.md
- [x] 3.7 Run `make test-click-router` (or `cargo test -p click-router`) and `make clippy`; both pass

## 4. Route form

- [x] 4.1 Add `ogTitle`, `ogDescription` and `ogImageUrl` to the route types in `ui/dashboard/src/services/api.ts` and the dev fixtures in `config/development.ts`
- [x] 4.2 In `RouteForm.tsx`, show Preview title, Preview description and Preview image URL fields under the "Enable OpenGraph" switch only while it is on, keeping their values when it is turned off; add a short help line that apps such as Slack and Facebook cache previews for a while. Extend `RouteForm.test.tsx`: fields appear and disappear with the switch, and values survive switching off and on
- [x] 4.3 Add form validation matching the API (title required when on, the length limits, `https` image URL), shown at the field and blocking the save; extend `RouteForm.test.tsx` for each error and for a valid save whose payload includes the three fields
- [x] 4.4 Check the form at 360px width in devtools: the new fields fit without horizontal overflow (manual check)

## 5. Integration

- [x] 5.1 Run `make test` and `make test-ui`, and `npm run build` in `ui/dashboard`; all succeed
- [x] 5.2 In the local Docker Compose setup, create a route with OpenGraph on, a title, description and image URL; `curl -A "Slackbot-LinkExpanding 1.0"` the short link returns the preview page with those tags, `curl -A "Mozilla/5.0 ... Chrome/..."` returns the redirect, and the route's click count rises only for the browser request
- [x] 5.3 Edit the preview title and confirm the next crawler request (bypassing caches) returns the new title, showing the change propagated through Dynamo to the router

## Workflow follow-up

- Archive the change once implemented and reviewed, creating the `link-previews` spec.
