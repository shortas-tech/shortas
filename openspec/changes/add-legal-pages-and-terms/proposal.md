# Proposal

## Why

Shortas has no terms, privacy policy, cookie policy or data processing agreement. The dashboard's Terms and Privacy links lead nowhere, and nobody has agreed to anything. This has to be in place before the first customers, and before Google Analytics (change `add-landing-analytics-consent`).

## What Changes

- Publish four pages on the landing site: Terms, Privacy, Cookies and Data processing agreement (DPA). They describe what the service really does.
- Link to them from the landing page, the dashboard and the customer guide.
- Ask every user to accept the Terms once after sign-in, and again after a material change. Store who accepted which version and when.
- **BREAKING**: the API and the MCP server refuse users who have not accepted the current Terms. Short links keep redirecting.
- Serve web fonts from Shortas instead of Google, so opening a page no longer sends the visitor's IP address to Google.
- The landing site answers unknown addresses with a 404 page. Today they show the home page.

Not included:

- A cookie banner and Google Analytics: see `add-landing-analytics-consent`.
- Deleting or exporting an account in the dashboard. The privacy policy names an email address for such requests.
- Shortening or masking the visitor IP addresses kept with clicks.
- Translations, signed DPAs, and showing acceptances in the admin panel.

## Capabilities

### New Capabilities

- `legal-pages`: the public policy pages, their versions, and where they are linked.
- `terms-acceptance`: asking users to accept the Terms, recording it, and refusing access until they do.
- `web-fonts`: where Shortas pages load their fonts from.

### Modified Capabilities

- `landing-page`: the footer also groups links to the policy pages, and unknown addresses get a 404.
- `dashboard-page-layout`: the footer's Terms and Privacy links open the published pages.

## Impact

- **Landing page**: static pages built from Markdown, a 404 page, footer, fonts, and nginx settings.
- **API**: a table, a check in the auth middleware, an endpoint, fields on `/user/me`, and settings for the Terms version and address.
- **Dashboard**: an acceptance screen, footer links, a setting for the landing address, and fonts.
- **Admin panel and Keycloak themes**: fonts only.
- **Customer guide**: links to the policy pages.
- **Deployment**: `publish-site.sh`, the Terraform `site` module, and the Compose files.
- **Company details**: there is no legal entity yet. The texts use "Shortas Ltd" with template details, kept in one file.
- **Needed from the owner before publishing**: a registered legal entity, its address and country, a privacy contact, and a lawyer's review of the texts.
