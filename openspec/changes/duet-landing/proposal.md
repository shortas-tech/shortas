# Proposal

## Why

The landing page has the new colours and fonts since `duet-look`, but it looks plainer than the Duet mockup the look was chosen from. That change allowed lime only for revenue and petrol only for clicks, links and what is selected. This helps in the dashboard, where a colour has to mean something. On a page that has to win a visitor in a few seconds it takes away what makes the brand recognisable.

## What Changes

The landing page gets the look of the mockup (`~/campanto-brand/round-2/duet/mockup.html`):

- **Hero:** "bring in sales" in petrol with a lime underline, and a small petrol and lime mark beside "For marketing teams and agencies".
- **Hero example:** a frame with a petrol and lime line on top, a legend for clicks and revenue, the total as a lime label, and a dark bar at the bottom.
- **Conversion tracking:** the example is framed, and its funnel runs from petrol through teal to lime.
- **Labels:** "Included in Pro and Agency" is a lime label wherever it appears on a light background.
- **Agencies:** the example is framed, and the roles have petrol and lime labels.
- **Pricing:** one table of four joined columns instead of four cards. Pro has a light lime background and the petrol and lime line on top.
- **Closing section:** dark, with a lime "Start free" button.
- **Sections the mockup leaves out** (features, AI assistants, how it works, FAQ) get the same headings, icons and frames.

The rule about colours is relaxed for the landing page only. In the dashboard, admin panel and guide, petrol and lime keep their strict meaning.

Not part of this change:

- Texts, prices, links, and the sections and their order.
- The Shortas name and logo, which stay until the rebrand.
- The legal pages, the 404 page and the sharing image.
- The dashboard, admin panel, guide and sign-in pages.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `figure-colours`: the landing page may use petrol and lime as brand accents; the strict rule stays for the other surfaces.
- `landing-page`: the hero's example names its two colours in a legend, and accents never stand in for words.
- `landing-pricing`: the options are columns of one table, and Pro stands out by more than colour.

## Impact

- `ui/landing/src`: `index.css`, `App.css`, and the styles and markup of most sections. Their tests for content stay as they are.
- `ui/DESIGN.md`: the shared colours and the landing rules.
- No new dependencies, and nothing changes in the APIs or the infrastructure.
- This goes before `mirror-dashboard`, which touches none of these files except `ui/DESIGN.md`. It replaces the separate design round for the landing page.
