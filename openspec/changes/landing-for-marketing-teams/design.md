# Design

## Context

See proposal.md for the motivation. `ui/landing` is a Create React App single page: one component, stylesheet and test file per section, put together in `App.tsx`. Runtime settings come from `env.js` through `config/runtimeEnv.ts`.

Facts that shape the approach:

- The public repository is `FlyingCow/shortas`. Development moved to `shortas-tech/shortas`, which is private, so links to it return 404 for visitors. Discussions are off in the public repository.
- `shortas.com` serves this page. `shortas.work` is the documentation site.
- `nginx.conf` serves `index.html` with status 200 for unknown page paths, so a missing page looks like it exists.
- Free has neither conversions nor the MCP server (`plan-entitlements`), although conversions are the page's main message.

## Goals / Non-Goals

**Goals:**
- Keep the page's current look, stylesheet variables and component conventions. The content changes, not the visual identity.
- Keep the copy easy to check against what the product does.

**Non-Goals:**
- Moving off Create React App, server rendering or adding a router. The legal pages change will decide how extra pages are served.
- Generating plan limits from the database. `Pricing.tsx` keeps its hand-copied values.

## Decisions

**Lead with conversions and mark them as Pro.** Click counts are what every shortener offers; revenue per link is what Pro sells. The hero gets a short line saying conversion tracking is included in Pro, next to "Start free".
- *Alternative:* lead with click analytics, which Free includes. It avoids the mismatch but gives no reason to pay.
- *Alternative:* add conversions to Free or offer a trial. That changes plans and billing, so it belongs in its own change, informed by real sign-ups.

**New components, one per section.** `Conversions`, `Agencies`, `Faq` and `ClosingCta` follow the existing pattern. `Stats` is deleted with its styles and test. `Hero`, `Features`, `AiAssistants`, `HowItWorks`, `OpenSource`, `Header` and `Footer` are edited in place. `Pricing` keeps its cards, and its self-hosting link to `#open-source` keeps working.

**FAQ with native `<details>` and `<summary>`.** They work with the keyboard and screen readers without any script. The answers restate rules from the `billing` and `plan-enforcement` specs, and a comment in the component names both so that they are updated together.

**Illustrations in HTML and CSS, not screenshots.** The current hero and AI sections already do this. They stay sharp, work on phones and don't go out of date with each dashboard change. Each carries a visible "Example" label and uses `go.yourbrand.com` instead of `shortas.work`, which is the documentation site and not a short-link domain.
- *Alternative:* real dashboard screenshots. They are more convincing but need demo data and upkeep. They can be added later.

**One place for outbound addresses.** A small `config/links.ts` holds the public repository and documentation addresses. Moving to another public repository is then a one-line change.
- *Alternative:* point to `shortas-tech/shortas` now. Visitors would get a 404 while it is private.

**Fixed metadata in `index.html`.** Title, description, canonical and social tags are static and name `https://shortas.com/`. Link preview crawlers generally don't run scripts, so values from `env.js` would not reach them. The `noscript` text gets a one-line description of the product.
- *Trade-off:* someone who deploys this page elsewhere has to edit the file. It is our own marketing site, so that is acceptable.

**Social preview image as a committed PNG**, 1200 x 630, at `public/og-image.png`, using the page's colors and headline.

**Change the sales address everywhere it is set.** The default lives in `runtimeEnv.ts` and three compose files and is listed in the README. The compose files set the value explicitly, so changing only `runtimeEnv.ts` would have no effect on a deployment.

## Risks / Trade-offs

- [A visitor signs up for Free expecting sales tracking] → The hero and the conversion section both say it is in Pro, and the pricing table shows it as not included in Free.
- [FAQ answers drift from the billing or limit rules] → The comment in the component names the specs, and tests check the key statements.
- [Developers find less about the technology] → The documentation has it, and the header, footer and open-source section link there.
- [The public repository falls behind the private one, so "open source" becomes less true] → See Open Questions. The copy says the code is MIT licensed and can be self-hosted, which holds for the published version.
- [The page goes live and sells before the legal pages exist] → The change can be deployed while billing is off. Turning on live billing waits for the legal pages.

## Migration Plan

1. Confirm that `sales@shortas.com` receives mail.
2. Check the server's `.env`: if it sets `REACT_APP_SALES_EMAIL` to the old address, change or remove it.
3. Update the compose file on the server, publish the landing image and redeploy the landing service.
4. Check the live page: `env.js` has the new address, `/og-image.png` loads as an image, and a link preview shows it.

To roll back, redeploy the previous image.

## Open Questions

- Will new versions keep being published to a public repository, and which one? Until that is decided the page links to `FlyingCow/shortas`. Another public repository only changes `config/links.ts`.
