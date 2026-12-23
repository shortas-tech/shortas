# Proposal

## Why

The landing page doesn't make its main point quickly, and it is hard work on a phone: at 360px wide it is 16,811px tall, about 21 screens. Almost every section is a centered heading above bordered cards, Features covers the same things twice, and on phones the agencies panel is cut off on the right.

## What Changes

- The page is rebuilt in the "ledger" direction ([mockup](mockups/ledger.html)): it reads like a sales report, with left-aligned headings, thin rules and large figures. Only pricing keeps its cards.
- The hero shows a ranked table of example links with clicks and revenue side by side, so visitors see that the most clicked link earned the least.
- Features becomes one list. The tabs and the six cards that repeat them are removed, along with the example views for click analytics and the live clickstream, which are described in words instead. The routing and QR code examples stay.
- The AI assistants section becomes the page's one dark section, taken from the [workbench mockup](mockups/workbench.html).
- On phones, features open one at a time and the agencies panel shows members or workspaces, not both. The page gets close to half its current height.
- The agencies panel is no longer cut off on phones.
- The open-source section is removed, with every GitHub and self-hosting link: the header icon, the mobile menu entry, the footer column, the note under pricing and the FAQ question about self-hosting. The page then offers one thing, the hosted service.
- Small text gets enough contrast. Today's emerald is too light for small text on white.
- All three mockups are kept with this change for reference.

Out of scope:
- The message, the order of the remaining sections, prices, plan limits, the other FAQ answers and link targets.
- The public repository and the documentation site, which keeps its self-hosting guide.
- The dashboard, the admin panel and the sign-in pages.
- The logo, fonts, page metadata and social preview image.
- A dark theme for the landing page.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `landing-page`: the hero example must let visitors compare clicks with revenue, each feature is presented once, nothing may be cut off on small screens, and text contrast and keyboard use become requirements for the whole page. The open-source section and links are removed.
- `landing-pricing`: the note about self-hosting is removed.

## Impact

- **Landing page** (`ui/landing/src`): `index.css`, `App.css`, and the components in `src/components` with their styles and tests. `Features` and `Hero` change most.
- **Design brief** (`ui/DESIGN.md`): the landing page's new look.
- **Dependencies, settings, API, dashboard and deployment**: no changes.
- Builds on the `feat/agy-design-skills` branch, which adds `ui/DESIGN.md` and the screenshot script used to check the result.
