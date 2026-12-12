# Design

## Context

See proposal.md (Why) and specs/link-previews/spec.md for the required behaviour.

Current state:

- `opengraph: bool` already flows from the dashboard switch through the API (`route_properties` in Postgres) and click-router-api (Dynamo) to the router's `RouteProperties`, and appears in `RouteChangedMessage`. Nothing reads it.
- The router runs every request through `FlowModules` in a fixed order: AcmeChallenge, Root, Blocked, QrCode, Conditional, NotFound, RedirectOnly. Each module can act at Start, UrlExtract, Register, BuildResult or End, and can stop a step with `FlowStepContinuation::Break`. `RedirectOnlyModule` skips hit registration by flagging the context in `handle_start` and jumping from Register to BuildResult.
- `core/modules/open_graph.rs` and `core/bot.rs` exist but are empty. `mod.rs` has the module commented out.
- `FlowRouterResult` has `Empty`, `Json`, `PlainText`, `Image`, `Proxied`, `Redirect`, `Retargeting` and `Error`, but no HTML.
- The only bot signal today is uaparser's device brand `"Spider"`, used by the router (to skip click IDs) and by click-tracker (to set `is_bot`).

## Goals / Non-Goals

**Goals:**
- Serve the preview page from the router without extra network calls: the page is built only from the cached route.
- Keep the person's redirect path unchanged in cost: one user-agent check, done only when the route has OpenGraph on.

**Non-Goals:**
- Changing how click-tracker classifies bots, or bot click counts for other bots.
- A general HTML templating system in the router.

## Decisions

### Three nullable columns, not a JSON blob
Add `og_title`, `og_description` and `og_image_url` as nullable text columns on `route_properties`, and matching `Option<String>` fields (`#[serde(default)]`) on every `RouteProperties` copy: api entity and DTO, `shortas-common`, `click-router-api` model, DTO and contracts, router model, and the icon worker's message DTO. They follow the same path as `opengraph`.
- *Alternative:* a single `opengraph_json` like `bundling_json`. Rejected: the fields are fixed, validated individually and shown individually in the form, and a later image upload only needs to fill `og_image_url`.
- `serde(default)` keeps routes already in Dynamo and messages already queued readable during rollout.

### Validation lives in the API, mirrored in the form
The API validates on create and update: with `opengraph` on, a trimmed title is required. Limits apply whenever a field is present (title 200, description 500 characters; image URL an absolute `https` URL of at most 2048 characters). Errors name the field, like the existing destination-scheme check. The form runs the same checks for immediate feedback, but the API is the enforcement.
- Fields are kept when the switch goes off, and only validated for limits then, so turning OpenGraph back on restores them.

### Explicit preview-crawler list in `core/bot.rs`
A small case-insensitive substring list of preview fetchers' user-agent tokens: `facebookexternalhit`, `Facebot`, `Twitterbot`, `Slackbot-LinkExpanding`, `Slack-ImgProxy`, `LinkedInBot`, `Discordbot`, `TelegramBot`, `WhatsApp`, `SkypeUriPreview`, `Pinterestbot`, `redditbot`, `Embedly`, `vkShare`, `Iframely`, `Applebot`, `Mastodon`, `Google-PageRenderer` (Google Chat). It is matched against the raw user agent already extracted by `UserAgentStringExtractor`, with no uaparser call. WhatsApp is matched only at the start (`WhatsApp/…`), which is all its fetcher sends, so a browser whose user agent merely mentions WhatsApp is not taken for it.
- *Alternative:* reuse the uaparser `"Spider"` device brand. Rejected: WhatsApp (`WhatsApp/2.x`) and Skype don't match it, and a missed crawler silently shows the destination's preview instead. It also matches search spiders that don't need a preview page.
- *Alternative:* serve the page to any `"Spider"` too. Rejected for v1 for the same reason: it would change what search engines see.
- iMessage sends a user agent containing `facebookexternalhit` and `Twitterbot`, so it is covered by those tokens.

### `OpenGraphModule` placed after NotFound, before RedirectOnly
Registered in the module list between NotFound and RedirectOnly, so Blocked and NotFound have already ended the flow for routes that don't redirect.
- **Start:** if `main_route` exists, its status is `Active`, `properties.opengraph` is on, it has a non-blank title and the user agent is on the preview list, set an `is_open_graph` flag in the context. It uses `main_route`, not the conditional `out_route`, because the preview belongs to the short link and not to one destination.
- **Register:** if the flag is set, jump to BuildResult and `Break`, the same way `RedirectOnlyModule` does, so no hit is registered. This must run before RedirectOnly's own Register handling, which ordering gives us.
- **BuildResult:** if the flag is set, set the result to the new `FlowRouterResult::Html(String, StatusCode)` with status 200, and `Break` so Conditional and other builders don't overwrite it. Building happens here, not in Start, so the page is built only once the flow commits to it.
- It needs no feature setting in config. It is always registered and does nothing unless a route opts in.

### `FlowRouterResult::Html`
A new variant. The response adapter answers it with `Content-Type: text/html; charset=utf-8`, `Cache-Control: public, max-age=300`, and `X-Robots-Tag: noindex`, so search engines that happen to match the list don't index the stub page.

### The page
Built with `format!` from a fixed template, with every value passed through one HTML-attribute escape function (`&`, `<`, `>`, `"`, `'`). Tags: `<title>`, `og:title`, `og:description`, `og:image`, `og:url` (the short link's own `https` address, built from the request host and path), `og:type` = `website`, `twitter:card` (`summary_large_image` when there is an image, otherwise `summary`), `twitter:title`, `twitter:description`, `twitter:image`. Tags for blank optional fields are left out. The body holds a plain link to the destination for any client that renders it, with no meta refresh and no script.
- *Alternative:* a template crate (askama). Rejected: one fixed template doesn't justify a dependency, and a single escape function is easy to test.

## Risks / Trade-offs

- [A preview fetcher missing from the list] → it falls back to today's behaviour (redirect and the destination's preview), never a broken link. The list is in one file with tests per entry, so adding one is cheap.
- [Someone spoofs a crawler user agent] → they see the owner's own preview text, which is public anyway, and their hit isn't counted. No destination secrets are exposed: the page links to the same destination a redirect would.
- [Platforms cache previews for days (Facebook, LinkedIn, Slack)] → our 5-minute `Cache-Control` only bounds our side. Owners may need the platform's own refresh tool, and the dashboard help text should say so.
- [Owners point `og_image_url` at an unsafe host] → only `https` is enforced in v1. Running it through the Safe Browsing checks is a follow-up, noted in the proposal as out of scope.
- [Preview fetches disappear from bot click counts] → intended (spec: preview fetches are not clicks). Bot counts on routes with OpenGraph on will drop compared with today.
- [Suspended or inactive routes] → verified during implementation: the API publishes a route suspended by plan (or on a suspended domain) to the router as `Blocked` with reason `plan` (`served` in the API's route service), so the Blocked module answers it before this module runs. "Inactive" is only a dashboard filter value: neither the API nor the router has such a route status. Flow tests cover blocked, plan-suspended and unknown links.

## Migration Plan

1. Deploy the Postgres migration (three nullable columns, no backfill).
2. Deploy the API, click-router-api, icon worker and router with the new optional fields. Every reader defaults missing fields to `None`, so the services can roll out in any order.
3. Deploy the dashboard last, once the API accepts the fields.

Rollback: revert the router to stop serving the page (routes go back to plain redirects). The columns can stay, since nothing breaks if they are unused.
