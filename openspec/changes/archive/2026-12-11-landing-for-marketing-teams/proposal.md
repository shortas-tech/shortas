# Proposal

## Why

Shortas is about to be sold, but its landing page persuades developers to clone the repository: it leads with Rust, its steps start with "Deploy It", and its last call to action is "Read the Architecture". The first paying customers should be marketing teams and small agencies, so the page has to explain what they gain and lead them to sign up.

## What Changes

- The hero, the feature copy and the steps are rewritten for marketing teams and small agencies. The main message is knowing which links bring in sales.
- Conversion tracking, the strongest reason to buy Pro, gets its own section, marked as a Pro feature. Today it is one line in the pricing table.
- A new section for agencies shows one workspace per client, custom domains, and team roles.
- "How It Works" describes the hosted service: add a domain, create a link, see results.
- A new FAQ answers what buyers ask before paying: cancelling, going over a limit, whose plan counts in a shared workspace, and self-hosting.
- The AI assistants and open-source sections stay but get shorter. The open-source section now describes the open-source edition: free to self-host, without newer features such as AI assistants, which stay in the private repository.
- The "By the Numbers" section is removed. Its closing call to action is replaced by one that leads to signing up or contacting sales.
- The page makes no claim the product can't back up, marks sample figures as examples, and no longer names Google Safe Browsing.
- The default sales address changes from `sales@shortas.work` to `sales@shortas.com`.
- Page metadata names `https://shortas.com/` instead of the docs site, and the missing social preview image is added.
- The link to GitHub Discussions is removed, because that feature is off in the public repository.

Out of scope:
- Terms, privacy policy, company details and an abuse contact. They need the legal seller's details and come in a separate change, **before Shortas takes real payments**.
- Replacing the Safe Browsing provider.
- Changes to plans, prices, limits or entitlements, including a Pro trial or yearly billing.
- Visitor analytics on the landing page, translations, a blog and customer testimonials.

## Capabilities

### New Capabilities
- `landing-page`: what the public landing page tells visitors and where it leads them. Covers its audience and message, sections, navigation, calls to action, the rules for honest claims, and how it appears when shared or found in search.

### Modified Capabilities
- `landing-pricing`: the default sales address becomes `sales@shortas.com`, and the self-hosting note is about the open-source edition.

## Impact

- **Landing page** (`ui/landing`): most section components, their styles and tests; new sections for conversions, agencies, FAQ and the closing call to action; `Stats` removed; `public/index.html`, `public/manifest.json`, a new `public/og-image.png`; the default in `runtimeEnv.ts`; the README.
- **Deployment**: the default of `REACT_APP_SALES_EMAIL` in `ui/docker-compose.yml`, `infra/hetzner/docker-compose.app.yml` and `infra/hetzner-budget/docker-compose.yml`. A server whose `.env` sets the old address must be updated by hand.
- **Documentation site**: it is published from the public repository, which lacks the AI assistants guide the page links to. `docs/api/mcp.md` has to be published there.
- **API, dashboard and database**: no changes.
