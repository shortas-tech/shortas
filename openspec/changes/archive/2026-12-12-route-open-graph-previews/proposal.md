# Proposal

## Why

When a short link is shared in Slack, WhatsApp, X or similar apps, the preview card shows whatever the destination page declares, and the route owner has no say in it. The route form already has an "Enable OpenGraph" switch that is saved and synced to the router, but nothing reads it, so turning it on does nothing. Owners expect it to let them choose how their link looks when shared.

## What Changes

- A route gains three preview fields: title, description and image URL. They are saved with the route and synced to the router like the existing `opengraph` flag.
- The "Enable OpenGraph" switch in the route form reveals these fields. A route cannot be saved with the switch on and no title. Description and image are optional.
- When the switch is on and a known link-preview crawler (for example facebookexternalhit, Twitterbot, Slackbot, LinkedInBot, Discordbot, TelegramBot, WhatsApp, SkypeUriPreview, Pinterest) requests an active route, the router answers with a small HTML page carrying Open Graph and Twitter card tags built from those fields, instead of redirecting. Everyone else is redirected as today.
- Preview pages served to crawlers are not recorded as clicks.
- Routes that are blocked, inactive, suspended by their plan or not found never get a preview page.
- The image URL must be an `https` address. Title and description have length limits.
- The feature is available on every plan. No entitlement key is added.

Out of scope: uploading preview images (a later change can fill the same image field), scraping destination pages for default previews, showing a preview card in the dashboard, checking the image URL against threat lists, and exposing the preview fields through the MCP server.

## Capabilities

### New Capabilities
- `link-previews`: what a route owner can set as the preview of a short link, how it is validated, and what link-preview crawlers are served when they fetch the link.

### Modified Capabilities

None. The route form switch is already covered by `dashboard-form-controls`, and its look does not change.

## Impact

- **API** (`api/`): route entity, DTOs and validation; Postgres migration adding the three columns to route properties; repository reads and writes.
- **Route sync**: `shortas-common`, `click-router-api` (DTOs, contracts, Dynamo store) and the `RouteChangedMessage` used by `route-icon-worker` carry the new fields.
- **Router** (`redirect/click-router`): route model fields, a preview-crawler check, the currently empty `open_graph` module registered in the flow, and a new HTML result type.
- **Dashboard** (`ui/dashboard`): `RouteForm` fields shown under the switch, the title-required check, and API types.
- No changes to analytics storage or stats queries.
