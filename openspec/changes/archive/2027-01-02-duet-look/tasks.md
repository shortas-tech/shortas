# Tasks

## 1. Dashboard

- [x] 1.1 Take screenshots of every dashboard page at 1440px and 360px in both themes as the baseline; verify there is one file per page, width and theme
- [x] 1.2 Put the colours from design.md in `DesignSystem.css` for both themes and add the `--figure-*` names; add a test that computes the contrast of each text colour on each surface and verify it passes at 4.5:1
- [x] 1.3 Replace Inter with DM Sans and Bricolage Grotesque; verify with the browser's network log that fonts load only from the dashboard's own address
- [x] 1.4 Use the clicks and revenue colours in figures, bar lists, charts, the heatmap, the world map and its legend, and draw conversions in ink; verify with a search that no chart uses another colour name
- [x] 1.5 Show rises and good statuses in the normal text colour, falls and bad statuses in red, and waiting states with a dashed outline; verify tests cover a rise, a fall, Active, Blocked and Pending
- [x] 1.6 Replace the remaining fixed colours except the logo and the QR choices; verify with a search that lists only those
- [x] 1.7 Update the shared colours, type and dashboard rules in `ui/DESIGN.md`; verify every value matches the CSS
- [x] 1.8 Compare all pages with the baseline in both themes; verify nothing is cut off or overlaps, and no page scrolls sideways at 360px

## 2. Admin panel

- [x] 2.1 Copy the light values and fonts to `ui/admin/src/index.css`; verify its tests pass and its values equal the dashboard's light ones
- [x] 2.2 Show good statuses in the normal text colour; verify tests cover an active and a blocked route
- [x] 2.3 Update the admin rules in `ui/DESIGN.md` and check every page at 1440px and 360px; verify the dark bar and "Admin" label are still there

## 3. Landing page

- [x] 3.1 Put the colours and fonts in `src/index.css` and `pages/pages.css`, and make the main buttons ink; verify the tests pass and no request goes to a font service
- [x] 3.2 Draw clicks and revenue in their colours in every example, and mark paid plans without indigo; verify the page beside the dashboard in the same browser
- [x] 3.3 Make a new `og-image.png` with the new look; verify its size and that it is readable when shown small
- [x] 3.4 Update the landing rules in `ui/DESIGN.md` and check the page, legal pages and 404 page at 1440px and 360px; verify the page stays under 10,000px tall on a phone

## 4. Guide

- [x] 4.1 Put the colours and fonts in `theme.css`; verify the guide builds and its tests pass
- [x] 4.2 Recolour the four diagrams; verify each is readable at 360px and keeps its text alternative
- [x] 4.3 Take the dashboard screenshots again with `screenshots/take.mjs`; verify all seven show the new look and example data only
- [x] 4.4 Update the guide rules in `ui/DESIGN.md`; verify the page in both themes

## 5. Sign-in pages

- [x] 5.1 Put the colours and fonts in the three Keycloak themes; verify on the local stack that sign-in, registration, password reset and two-factor setup look like the landing page at 1440px and 360px
- [x] 5.2 Check the account and admin consoles in both of their themes; verify logos, buttons, links and active items are readable
- [x] 5.3 Verify in the browser's network log that no Keycloak page contacts a font service

## 6. Together

- [x] 6.1 On the local stack go from the landing page through registration to the dashboard; verify typefaces, text colour and main button are the same at each step
- [x] 6.2 Search all surfaces for the old cobalt, emerald, indigo and navy values; verify only the logo, icons and QR choices are left
