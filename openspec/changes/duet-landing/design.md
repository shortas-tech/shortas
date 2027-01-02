# Design

## Context

`duet-look` gave all surfaces the same colours and fonts. The Duet mockup was drawn from our landing page's own texts, so most of its sections match ours one to one. It was made to choose a brand, though: it leaves out features, AI assistants, how it works and the FAQ, and carries the Campanto name and logo.

The mockup lives outside the repository, in `~/campanto-brand/round-2/duet/`. The values needed from it are below, so this file is enough to build from.

## Goals / Non-Goals

**Goals:**

- Placed side by side, the landing page and the mockup look like the same design.
- The four sections without a mockup look as if they belong to it.
- The rule that gives the dashboard's colours their meaning stays intact.

**Non-Goals:**

- New texts, sections or examples, or another order.
- The rebrand. Nothing in the name, logo or icons changes.

## Decisions

### Landing may decorate, data may not

Petrol and lime become accents on the landing page, but in its examples clicks stay petrol and revenue stays lime. Allowing accents everywhere was rejected: the dashboard's next step, the mirrored ranking, depends on the two colours having one meaning each.

There is one exception. The example funnel runs from petrol (clicks) through teal (added to cart) to lime (purchase), as in the mockup, although the dashboard draws the later steps in ink. The steps lead from a click to a sale, each is named and has its number, and it is the picture of what the product does.

### Added colours

They go in `src/index.css` beside the existing ones.

| Use | Value |
|---|---|
| Light petrol background, its edge | `#E6F2F4`, `#B4D7DF` |
| Light lime background, its edge | `#EFF7DE`, `#C5DF8D` |
| Background of the Pro column | `#F9FCF4` |
| Middle step of the funnel | `#2D8A76` |
| Petrol button when pointed at | `#0A4655` |
| Lime button, and when pointed at | `#82BE14`, `#92D11C`, both with ink text |
| Petrol and lime on dark | `#5FD0DE`, `#9CE024` |

Lime text on a light background is always `#436B05`. The bright lime is never a text colour there.

### Shared pieces

- **The line:** 4px, left half petrol and right half lime. It is on top of the hero's example and the Pro column only. On every frame it would lose its effect; the other frames open with the 2px ink line they have now.
- **The mark:** two short bars, petrol above lime. It replaces the black dot in the hero and in the example's bottom bar.
- **The frame:** a 1px strong border, 3px corners, a header on the tinted background and rows with 20px at the sides. Used by the examples in the hero, conversion tracking and agencies.
- **Section headings:** the 2px ink line goes under the heading instead of above the first table.
- **Icons and step numbers:** petrol. The check marks in pricing are dark lime, as in the mockup.
- **Heading weight:** 700 instead of 800 for the hero, sections and closing section, as in the mockup.

All of them are classes in `App.css`, so each section uses the same ones.

### Section by section

| Section | Change |
|---|---|
| Hero | Petrol "bring in sales" with a lime underline, drawn as a background so it follows a line break; framed example with line, legend, lime total, dark bottom bar |
| Conversion tracking | Framed example; funnel colours; lime label |
| Agencies | Framed example; Owner label dark, Admin petrol, User lime, Pending dashed as now |
| Features | Petrol numbers; framed examples; order and behaviour unchanged |
| AI assistants | Stays dark; the label uses lime on dark; the button stays light |
| How it works | Petrol step numbers |
| Pricing | One frame with four columns; Pro tinted, with the line, a lime "Most popular" label and a petrol button |
| FAQ | The heavy line under the heading; petrol arrows |
| Closing | Dark, full width; lime "Start free", outlined "Contact sales" |

The hero's and header's "Start free" stay ink, so the button a visitor presses looks like the one on the registration form. The petrol and lime buttons appear once each.

"+18% vs previous 30d" keeps the normal text colour. The mockup has it in lime, but a rise is the one thing the dashboard deliberately doesn't colour, and the two should not disagree on a figure.

### Two dark sections

The closing section becomes the second dark one, after AI assistants. Three light sections lie between them, so each still stands out. Leaving the closing section light was rejected: it is the last chance to sign up, and the mockup's ending is among its strongest parts.

### Pricing stays four articles

The markup keeps one `article` per plan, which the tests and screen readers rely on. Only the grid changes: no gaps, shared borders, and subgrid or flexible height to keep the buttons on one line.

## Risks / Trade-offs

- [A visitor may read lime accents as revenue] → The legend names both colours in the example, where it matters.
- [More frames make the page taller on phones] → The page is 8,966px at 360px wide now; it has to stay under 10,000px.
- [The legend takes room in the example's header on phones] → It wraps to its own line, above the sort buttons.
- [Two sets of rules for the same colours] → `ui/DESIGN.md` states the difference once, under the shared colours.

## Migration Plan

A normal release of the landing page. Rollback is reverting the commit.
