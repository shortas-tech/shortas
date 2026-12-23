# Design

## Context

See proposal.md for motivation and `ui/DESIGN.md` for the design rules. The page is a React 19 app built with Create React App: one component and one CSS file per section, shared classes in `src/App.css`, tokens in `src/index.css`. It is rendered only in the browser. The component tests check copy, links and example interactions, and jsdom applies no layout or media queries, so layout has to be checked in a real browser.

The mockups are single HTML files with their own scripts. They settle the look, not the code.

## Goals / Non-Goals

**Goals:**
- Match `mockups/ledger.html` in layout, type and rhythm at 360px, 768px and 1440px.
- Keep the page under 10,000px tall at 360px wide with everything in its initial state (the mockup is 8,907px).
- Keep the remaining component names, anchors, addresses and settings, so that links and deployment are unaffected.

**Non-Goals:**
- Pixel equality with the mockup.
- Moving off Create React App, or sharing styles with the dashboard.

## Decisions

### Restyle the components in place
Each section keeps its component and CSS file, and its markup changes where the layout needs it. The mockup's HTML is not pasted in: it repeats its content in markup and script, and would replace typed data and tested behavior. Alternative: build a second page and switch over. That means two sets of components for no gain, since the page can be reviewed on the branch.

### Shared ledger styles in `App.css`
Section heads (heading left, summary right), rules, small mono labels, option buttons and the "Example" and Pro labels are used by most sections, so they live in `App.css`. Section files hold only what is specific to them. The centered `.section-header` and card styles that nothing uses any more are deleted.

### Tokens: extend, don't rename
Existing token names stay. Added are an emerald for small text (`#047857`), a strong rule color, and the few colors the dark section needs. `--color-emerald` stays for bars and large figures. Muted text on tinted or highlighted backgrounds uses `--color-text-secondary`. Alternative: darken `--color-emerald` everywhere, which would dull the bars for no accessibility gain.

### The hero table is a table on wide screens and stacked rows on phones
One markup serves both: a list of rows laid out with CSS grid, each with labelled figures. Column headings show on wide screens, and the labels inside the rows show on phones. Both bars are always visible, and sorting changes only the order. This keeps the current list and button behavior and its tests. Alternative: a real `<table>`, whose rows can't be buttons and which stacks poorly on phones.

### Features choose their form by screen width in script
Below 768px a feature's name is a button with `aria-expanded`; above it, the name is a plain heading and every description is shown. A small `useIsNarrow` hook reads `matchMedia` and treats a missing `matchMedia` (jsdom) as wide. Doing this only with CSS, as the mockup does, leaves buttons on wide screens that claim to be closed while their text is visible. Several features can be open at once, so opening one doesn't move the page under the visitor.

The analytics and clickstream example views are removed with the tabs. They are the largest part of `Features.tsx` (694 lines) and the hero already shows analytics.

### Agencies: one list at a time on phones
Below 768px, two buttons switch between members and workspaces, and small buttons above the members choose the client. The switch is state plus a CSS class, so both lists stay side by side on wide screens. Grid columns get `minmax(0, 1fr)` so that long addresses can't widen the panel, which is today's cut-off bug.

### AI assistants is the only dark section
It takes the look of `mockups/workbench.html` with the ledger's square labels and prompt, action and result layout. One dark section marks the middle of the page; a second would weaken it. It is styled with its own class, not a theme switch.

### Open source is deleted, not hidden
`OpenSource`, `GithubIcon`, `REPO_URL` and their tests go, along with `#open-source`. A test checks that the page has no GitHub link and doesn't mention an open-source edition or self-hosting. Documentation links stay, because customers need the setup guides.

## Risks / Trade-offs

- [Old links to `#open-source` have no target] → They open the top of the page, which is acceptable for an anchor used mainly by our own pricing note.
- [The landing page looks less like the dashboard, which keeps rounded cards] → Logo, fonts, ink, cobalt and amber stay shared. Bringing the dashboard closer would be a separate change.
- [Fewer interactive examples could make features less convincing] → Routing and QR code examples stay, and the mockups keep the removed ideas on record.
- [Mono capitals and rules can feel technical to marketers] → Mono is used only for small labels, addresses and figures, never for sentences.
- [Layout can regress without a failing test] → Check in a browser at three widths with `shot.mjs`, which reports page height and sideways overflow.

## Migration Plan

Deploy the landing container as usual. No data, settings or addresses change. To roll back, deploy the previous image.
