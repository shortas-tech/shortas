# Tasks

## 1. Shared pieces

- [ ] 1.1 Take pictures of the landing page and the mockup at 1440px and 360px as the baseline; verify the page's height at 360px is noted
- [ ] 1.2 Add the accent colours from design.md to `src/index.css`; add a test that computes the contrast of each text colour on its background and verify it is at least 4.5:1
- [ ] 1.3 Add the line, the mark, the frame, the petrol and lime buttons, and the new section heading to `App.css`; verify every section's heading shows the line under it

## 2. Sections in the mockup

- [ ] 2.1 Hero: accented heading, mark, and framed example with line, legend, lime total and dark bottom bar; verify with a test that the legend names clicks and revenue, and that decorative marks are hidden from screen readers
- [ ] 2.2 Check the hero at 360px; verify the underline follows a line break and the legend is visible
- [ ] 2.3 Conversion tracking: framed example, funnel colours and lime label; verify revenue figures are lime and "+18%" has the normal text colour
- [ ] 2.4 Agencies: framed example and role labels; verify each role is readable at 360px
- [ ] 2.5 Pricing: one frame with four columns; verify the buttons are on one line at 1440px, two by two at 900px, stacked at 360px, and that existing tests pass
- [ ] 2.6 Closing section: dark with the lime button; verify the focus indicator is visible on both buttons

## 3. Sections without a mockup

- [ ] 3.1 Features: petrol numbers and framed examples; verify descriptions still open and close on a phone
- [ ] 3.2 AI assistants, how it works and FAQ as in design.md; verify each beside the sections of the mockup

## 4. Check and document

- [ ] 4.1 Update the shared colours and the landing rules in `ui/DESIGN.md`, including the two dark sections and the joined pricing table; verify every value matches the CSS
- [ ] 4.2 Put the page beside the mockup at 1440px; verify every row of the table in design.md, and list what still differs
- [ ] 4.3 Check the page at 360px, 768px and 1440px; verify no sideways scrolling, contrast of at least 4.5:1 for text, and a height under 10,000px at 360px
- [ ] 4.4 Go through the page with the keyboard alone; verify the focus is visible on light and dark backgrounds
- [ ] 4.5 Run types, lint, tests and build; verify the legal pages and the 404 page look as before
