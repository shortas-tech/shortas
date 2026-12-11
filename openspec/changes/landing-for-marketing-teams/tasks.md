# Tasks

Component, `src` and `public` paths are in `ui/landing`. Each task updates the tests of the components it touches.

## 1. Addresses and settings

- [x] 1.1 Change the default sales address to `sales@shortas.com` in `src/config/runtimeEnv.ts`, `ui/landing/README.md`, `ui/docker-compose.yml`, `infra/hetzner/docker-compose.app.yml` and `infra/hetzner-budget/docker-compose.yml`. Verify the `runtimeEnv` and `Pricing` tests pass with the new address and that a search finds `sales@shortas.work` only under `openspec/`.
- [x] 1.2 Add `src/config/links.ts` with the public repository (`FlyingCow/shortas`) and documentation addresses, and use it in every component. Verify no component contains either address directly and the existing link tests pass.

## 2. Main message

- [x] 2.1 Rewrite `Hero`: heading about knowing which links bring in sales, "Start free" to the dashboard, "See pricing" to `#pricing`, the Pro note, and an illustration marked "Example" with a branded link and its clicks, conversions and revenue. Verify with tests for the heading, both links, the Pro note, the example label, and that "Rust" does not appear.
- [x] 2.2 Add `Conversions` at `#conversions`: funnel, net revenue, breakdowns by link, country and device, how it is installed, and the Pro label. Verify with tests for the anchor, the Pro label, the installation text and the "Example" label on any illustration.
- [x] 2.3 Add `Agencies` at `#agencies`: a workspace per client, clients' own domains, and roles. Verify with tests for the anchor and the three points.

## 3. Supporting sections

- [x] 3.1 Rewrite `Features` around conditional routing, custom domains, QR codes, click analytics and link checks. Verify tests find the five features and find neither "Rust" nor "Google".
- [x] 3.2 Shorten `AiAssistants`, use a branded example domain, mark the conversation as an example, and keep its dashboard link, guide link and Pro label. Verify its tests cover all of these.
- [x] 3.3 Rewrite `HowItWorks` as add a domain, create a link, see results, and remove the self-hosting guide button. Verify tests find the three steps in order and no "Deploy".
- [x] 3.4 Add `Faq` at `#faq` with native `<details>`, answering cancelling, limits, shared workspaces, payment and self-hosting, with a comment naming the `billing`, `plan-enforcement` and `mcp-server` specs. Verify each answer against those specs, and with tests for the click limit, cancelling and shared workspace statements.
- [x] 3.5 Shorten `OpenSource` to a description of the open-source edition and what it lacks, with links to the repository and the self-hosting guide, and match the self-hosting note in `Pricing` and the FAQ. Verify tests for the anchor, the MIT statement, the missing features and both links.
- [x] 3.6 Add `ClosingCta` with "Start free" and "Contact sales" using the configured address, and delete `Stats` with its stylesheet and test. Verify tests for both links and that nothing imports `Stats`.

## 4. Page frame

- [x] 4.1 Put the sections in the specified order in `App.tsx`. Verify `App.test.tsx` checks the full order and that every `#` link on the page has a matching section.
- [x] 4.2 Update `Header`: links to conversions, agencies, features, pricing, FAQ and docs, and "Start free" visible on phones without opening the menu. Verify tests for the links and the menu closing, and check the button at 360px.
- [x] 4.3 Update `Footer`: product, contact, documentation and open-source groups, the configured sales address, and no Discussions link. Verify tests for the groups, the address and the missing link.

## 5. Search and sharing

- [x] 5.1 Create `public/og-image.png` at 1200 x 630 with the headline in the page's colors. Verify its dimensions and that it is readable at chat preview size.
- [x] 5.2 Update `public/index.html` (title, description, canonical, social tags naming `https://shortas.com/` with an absolute image address, `noscript` text) and the name and description in `public/manifest.json`. Verify the built `index.html` contains them and no `shortas.work` address.

## 6. Integration checks

- [x] 6.1 Run the test suite and the production build. Verify both pass without warnings.
- [x] 6.2 Run the landing container and look at the page at 360px, 768px and 1440px. Verify there is no sideways scrolling, every navigation link reaches its section, the FAQ works with the keyboard only, and `/og-image.png` is served as an image.
- [x] 6.3 Publish `docs/api/mcp.md` to the public repository's documentation, then open every external link without being signed in. Verify each one loads.
- [x] 6.4 Read the whole page against the "Honest claims" and "Pro features are marked outside pricing" requirements. Verify every product claim matches a spec or a working feature.

## Workflow follow-up

- Deploy by following the migration plan in design.md, including the check that `sales@shortas.com` receives mail.
- Before turning on live billing, finish the separate change for terms, privacy policy, company details and an abuse contact.
