# Tasks

Component and `src` paths are in `ui/landing`. The look to match is `mockups/ledger.html`, except for AI assistants. Each task updates the tests of the components it touches; "looks right" means compared with the mockup at 360px, 768px and 1440px.

## 1. Foundation

- [x] 1.1 Add the new tokens to `src/index.css` and the shared ledger styles (section head, rules, small labels, option buttons, "Example" and Pro labels, balanced headings) to `src/App.css`. Verify the test suite and `npm run build` pass.
- [x] 1.2 Add the `useIsNarrow` hook in `src/hooks`, treating a missing `matchMedia` as wide. Verify with unit tests for wide, narrow, a change of width and a missing `matchMedia`.
- [x] 1.3 Remove open source: delete `OpenSource` with its styles and test, `GithubIcon`, `REPO_URL`, the header and mobile menu links, the footer column, the pricing note, and the FAQ question and mention. Verify with an `App` test that the page has no GitHub link and no mention of open source or self-hosting, and that the suite passes.
- [x] 1.4 Restyle `Header` and `Footer`, showing only the menu or the close icon. Verify their tests pass and both look right, with the menu open and closed.

## 2. Hero and conversion tracking

- [x] 2.1 Rebuild the `Hero` example as ranked rows with click and revenue bars for every link, keeping sorting and selection. Verify with tests that every row has both figures in both sort orders and that the existing tests pass, and that it looks right.
- [x] 2.2 Restyle `Conversions` with a ruled list beside the funnel. Verify its tests pass, and that at 360px the example address does not break mid-word.

## 3. Agencies and features

- [x] 3.1 Rebuild `Agencies` with the members and workspaces switch below 768px. Verify with tests for the switch and for choosing a client, and that at 360px every address and role is fully visible.
- [x] 3.2 Replace the tabs and cards in `Features` with one list: conditional routing, custom domains, QR code designer, click analytics and live clickstream, link checks, social previews and redirect codes. Keep the routing and QR code examples, and say that a link is blocked when a threat is found, not that it is caught before visitors click. Verify with tests that each feature appears once, that all descriptions show when wide, and that `aria-expanded` follows opening and closing when narrow.
- [x] 3.3 Delete the code, styles and icons that the old tabs and cards leave unused. Verify a search finds no unused class in `Features.css` or export in `Icons.tsx`, and the build has no warnings.

## 4. The rest of the page

- [x] 4.1 Restyle `AiAssistants` as the dark section from `mockups/workbench.html`. Verify its tests pass and that it looks right next to the light sections.
- [x] 4.2 Restyle `HowItWorks`, `Faq` and `ClosingCta` with rules instead of cards. Verify their tests pass and they look right.
- [x] 4.3 Restyle the `Pricing` cards and tighten them on phones. Verify its tests pass unchanged.
- [x] 4.4 Delete shared styles in `App.css` that nothing uses any more. Verify a search finds a use for each remaining class.
- [x] 4.5 Describe the landing page's new look in `ui/DESIGN.md`, including the small-text emerald token, and take open source out of its section order. Take the self-hosted alternative out of the Purpose in `openspec/specs/landing-pricing/spec.md`, which the archive step does not change. Verify every token it names exists in `src/index.css`.

## 5. Integration checks

- [x] 5.1 Run the full test suite and the production build. Verify both pass without warnings.
- [x] 5.2 Run `.claude/skills/agy-explore/scripts/shot.mjs` on the built page. Verify it is under 10,000px tall at 360px, has no sideways scrolling, no visible element past the right edge and no console errors, and look at every screenshot and at 768px.
- [x] 5.3 Check contrast in the built page, in light and dark sections, with rows selected. Verify small text is at least 4.5:1 and large text 3:1.
- [x] 5.4 Go through the page at 360px and 1440px with the keyboard only. Verify every control works, shows its focus, and none that is hidden gets it, and that the menu closes after choosing a section.
- [x] 5.5 Read the page against every requirement in the `landing-page`, `landing-pricing` and `brand-logo` specs. Verify no claim is new and every "Example" and Pro label is in place.
