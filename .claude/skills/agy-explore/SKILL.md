---
name: agy-explore
description: Explore visual directions for a Shortas page by having agy (the Antigravity CLI) make standalone HTML mockups, then screenshot, check and compare them. Use when the user asks for design options, mockups or a redesign of a landing, dashboard or admin page, or asks agy to design something. Never edits the real UI.
argument-hint: <page or section> [what to change]
---

# Explore designs with agy

agy makes the mockups. You write the brief, check the results and present them.
Nothing in the repository changes.

`agy` sends what it reads to an outside model provider. Give it only UI source,
`ui/DESIGN.md` and the relevant specs: never `.env` files, secrets or customer data.

## 1. Understand the page

Read `ui/DESIGN.md`, the page's source and its specs in `openspec/specs/`.
Screenshot the current page as a baseline and look at it. For landing, build
into the scratchpad with `npm run build -- --outDir <scratchpad>/...` and serve
that folder. Name its two or three real weaknesses: they drive the brief.

## 2. Prepare one folder per direction

Choose 2-3 directions that differ in layout and idea, not just colour. In the
scratchpad, make one folder for each, containing:

- `context/`: copies of `DESIGN.md`, the specs, the page's source and CSS, the
  brand SVG and the baseline screenshots
- `BRIEF.md`: the goal, the weaknesses, this direction's idea, what must stay,
  and the output rules below

Output rules to put in every brief:

- Write one file, `mockup.html`, with inline CSS and JS. Only Google Fonts may
  load from outside.
- Use the exact token values and real copy from `context/`. Invent no claims.
- Work from 360px to 1440px wide.
- Change nothing in `context/`.
- Shell commands are not available and end the run: use only file viewing and
  writing tools. List every file in `context/` so agy does not need to search.

## 3. Run agy

Run the directions in parallel, each as its own background command, from
inside its folder:

```sh
agy -p "Read BRIEF.md and everything in context/, then write mockup.html as the brief says. Use only file tools, never shell commands." \
  --mode accept-edits --output-format json --print-timeout 10m \
  --add-dir "$PWD" < /dev/null > result.json 2> err.txt
```

- Keep `conversation_id` from `result.json` for follow-ups.
- Success means `status` is `SUCCESS` and `mockup.html` exists. Check both: agy
  also reports `SUCCESS` when a denied tool (`denied_actions`) stopped it early.
- Never pass `--dangerously-skip-permissions`. If agy is blocked by a
  permission, tell the user.
- Leave the model at agy's default unless the user names one (`agy models`).

## 4. Check

```sh
node .claude/skills/agy-explore/scripts/shot.mjs <url or file> <output prefix>
```

It saves the full page at 1440px and 360px as numbered slices, and reports page
height, sideways overflow, elements past the right edge and console errors.
Look at every screenshot, compare the heights with the baseline, then read the
HTML for:

- invented claims, missing "Example" or Pro labels, wrong section order
- product details that are not in the current copy, such as tool names, limits
  or how a feature behaves: check each against the specs and the code
- colours, fonts or a logo that differ from `ui/DESIGN.md`
- missing focus styles, poor contrast, controls that do nothing

Then use the mockup in a browser at both widths: open the mobile menu, tabs and
FAQ, and go through the page with the keyboard only.

Send problems back with `--conversation <id>`, two rounds at most. Report
whatever is still wrong instead of hiding it.

Finish with `git status --short` to confirm that the repository is unchanged.

## 5. Present

For each direction give the idea, its main strength, its main cost and any
remaining problems, with absolute paths to the mockup and screenshots. Say
which you recommend and why, then ask which to take further. Do not start
building: larger changes go through an OpenSpec proposal first.
