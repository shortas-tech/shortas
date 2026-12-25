# Proposal

## Why

One documentation site serves customers, developers, operators and administrators, and suits none of them. Six of the ten subjects a customer needs have nothing usable, while the landing page sends customers to pages about event streams and self-hosting that contradict its own offer. The last rewrite (`2026-11-19-rewrite-documentation`) aimed for about 3,000 words on the site. Five weeks later it has about 15,300, with stale facts and links that lead to a 404 on GitHub.

## What Changes

- **Customer guide:** a new public site at `docs.<domain>` for customers of the hosted service. It covers links, domains, routing, statistics, conversions, workspaces, plans, blocked links, AI assistants and the API. It is released together with the product on AWS and both Hetzner setups.
- **Internal docs:** `docs/` becomes Markdown to be read on GitHub, rewritten from the code in two parts: `docs/develop/` for developers and `docs/operate/` for operators and system administrators. The click diagram and the AWS diagram stay.
- **Images instead of text diagrams:** every diagram drawn with characters is replaced by an SVG image in the Shortas style, drawn with agy. The guide gets drawings the same way, and real screenshots of the dashboard.
- **The Jekyll site goes:** layout, configuration, `Gemfile` and `CNAME` are removed.
- **API reference:** hand-written endpoint tables are replaced by the generated reference (Swagger).
- **Landing page:** its documentation links lead to the customer guide of the same environment, and the Architecture link is removed.
- **Checks:** CI fails when a link in the repository's Markdown is broken, a text diagram is added, or the guide doesn't build.

Out of scope: translations, versions of the guide for older releases, help inside the dashboard, changes to the product, and switching off the old site at shortas.work, which is published from `FlyingCow/shortas`.

## Capabilities

### New Capabilities

- `customer-guide`: the public guide for customers: what it covers, what it leaves out, where it is served, how it can be searched and used, and that it matches the released product.

### Modified Capabilities

- `landing-page`: the footer's documentation links lead to customer pages only, and documentation links lead to the guide of the same environment.

## Impact

- **New:** `ui/docs` (Astro Starlight, a new dependency that needs Node 22), its image, and a `docs` name in DNS, the AWS certificate and both Hetzner setups.
- **AWS:** `modules/site` serves single-page apps only, and `publish-site.sh` accepts only the React build layout. Both must learn a site of real pages. The environment's certificate is replaced by one that includes `docs.<domain>`.
- **Moved files:** Terraform tests read the AWS runbook and settings pages, every CloudWatch alarm links to the runbook, and about 30 files mention paths in `docs/`.
- **CI:** `.github/images.json`, the Terraform workflow's path filters, and a new docs check.
- **Readers:** the repository is public, so the internal docs stay readable by anyone, as they are now.
