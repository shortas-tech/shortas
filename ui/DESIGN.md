# Shortas UI design brief

Read this before designing or changing any Shortas UI. It is written for people
and for AI design tools that start without other context. The CSS files named
below are the source of truth: if a value here differs, the CSS wins, and this
file needs fixing.

## Product

Shortas makes short links on a customer's own domain and shows the clicks,
conversions and revenue behind each one. It is for marketing teams and small
agencies, not developers.

The character is crisp, calm and businesslike: light surfaces, navy ink, one
cobalt accent, real-looking data as the main visual. Amber is the brand's
signature dot, so use it sparingly.

## Three surfaces

| | `ui/landing` | `ui/dashboard` | `ui/admin` |
|---|---|---|---|
| For | Visitors deciding to sign up | Customers at work | Internal staff |
| Feel | Spacious, persuasive | Compact, clear | Dense, plain |
| Themes | Light only | Light and dark (`data-theme="dark"`) | Light only |
| Tokens | `src/index.css` | `src/components/DesignSystem.css` | `src/index.css` |
| Shared classes | `src/App.css` | `src/components/DesignSystem.css` | `src/index.css` |

Token names differ between the three, and the same name can hold a different
value (`--radius-sm` is 10px on landing, 4px in the dashboard, 6px in admin).
Use the names of the surface you are working on, and never copy across.

## Shared colours

| Role | Value |
|---|---|
| Ink, main text | `#0f172a` |
| Muted text | `#64748b` |
| Borders | `#e2e8f0`, stronger `#cbd5e1` |
| Primary (cobalt) | `#2563eb`, dark `#1d4ed8` |
| Brand amber | `#f59e0b`; for amber text on white use `#b45309` |

On landing, emerald `#059669` means revenue and indigo `#4f46e5` marks Pro.
Emerald `#059669` is only 3.8:1 on white: use it for bars and large figures,
and `#047857` for small text. Muted text drops below 4.5:1 on tinted
backgrounds: use `#475569` there.
Never use colour as the only signal.

## Type

- Inter for text on every surface.
- Plus Jakarta Sans for headings, on landing only.
- JetBrains Mono for links and code on landing.
- Tabular figures for metrics (`font-variant-numeric: tabular-nums`).

## Logo

A white "s" with an amber dot on a navy tile, followed by the lowercase
wordmark "shortas" ending in an amber dot. Copy the geometry from
`ui/brand/shortas-icon.svg`; never redraw it.

## Landing rules

`openspec/specs/landing-page/spec.md` decides content and section order.
`landing-pricing` and `brand-logo` in the same folder also apply. In short:

- Order: hero, conversion tracking, agencies, features, AI assistants, how it
  works, pricing, FAQ, open source, closing call to action, footer.
- The hero is about knowing which links bring in sales. It mentions neither
  the technology nor self-hosting.
- The primary action is "Start free", visible on phones without opening the menu.
- No invented customers, logos, testimonials, usage figures, uptime or
  compliance claims. Figures in illustrations carry a visible "Example" label.
- Features that Free lacks, such as conversion tracking and AI assistants, are
  marked as part of Pro.

Layout: content is at most 1180px wide, sections have 104px vertical padding
(72px on phones).

## Rules for every surface

- React and plain CSS. No Tailwind, UI kits, icon fonts or new dependencies.
  Icons are inline SVG.
- Reuse existing tokens and classes before adding new ones.
- No sideways page scrolling at 360px wide.
- Text contrast meets WCAG AA. Everything works by keyboard with a visible
  `:focus-visible` style.
- Respect `prefers-reduced-motion`.
- Use semantic HTML, with headings in order and labels on controls.
- Write short, plain sentences. No hype and no exclamation marks.

## Avoid

Purple-gradient "AI" styling, glass effects on everything, emoji as icons,
stock photos, long scroll animations, and rows of identical icon cards when a
real product view would say more.
