# Tasks

Groups 1 to 3 are the internal docs and can be merged without the rest. Groups 4 to 7 are the customer guide.

## 1. Link check

- [x] 1.1 Write the check for relative links and headings in tracked Markdown outside `openspec/`, refusing links that start with `/`, and code blocks that draw boxes or arrows from characters. Verify with sample files that it accepts good links and ordinary code, and names each kind of problem. The six text diagrams of today are listed as known until group 2 and 3 replace them.
- [ ] 1.2 Run it in CI on every pull request. Verify that a pull request with a broken link fails and names it, and one with a new text diagram too.

## 2. Developer docs

- [ ] 2.1 Draw the system overview, the custom domain flow and the notification flow with agy, as design decision 8 says, and move the click journey and AWS images to `docs/images/`. Verify every label and arrow against the code, that the SVGs load nothing from outside, and that they are readable on GitHub in light and dark and at phone width.
- [x] 2.2 Write `docs/README.md`: an index, the one-home rule and where new text belongs. Verify that every internal page is listed.
- [ ] 2.3 Write `docs/develop/setup.md` from the Compose files, configs and `Makefile`. Verify by following it from a fresh clone to a dashboard with sample data.
- [ ] 2.4 Write `docs/develop/architecture.md` from the code, with the images of 2.1. Verify every service, stream, store and port against code and Compose files, and that the page and its picture show on GitHub.
- [ ] 2.5 Write `docs/develop/contributing.md`: repository layout as a table with all services and apps, build and test, AWS emulators, notification templates, geolocation data, MCP. Verify by running each command.
- [x] 2.6 Rewrite the root README with the system overview, put the notification image in its worker's README, and trim the component READMEs to build, run and configure. Verify that no fact in them is also explained in `docs/`, and that clone and issue links lead to `shortas-tech/shortas`.

## 3. Operator docs

- [x] 3.1 Move the AWS runbook and settings to `docs/operate/`, with the Terraform tests, alarm links, workflow filters and comments that name them, and leave a stub at the runbook's old path. Verify that `terraform test` passes for `platform` and `services`, and that no other mention of the old paths is left outside `openspec/`.
- [x] 3.2 Draw the Hetzner hosts with agy and use the image in `infra/hetzner/README.md`. Verify every service's place against both Compose files, and that no text diagram is left on the list of known ones.
- [x] 3.3 Write `docs/operate/deployment.md` with the comparison of targets, the AWS diagram and what to do before going live. Verify each setting against the Compose files and Terraform.
- [ ] 3.4 Write `docs/operate/admin-panel.md`. Verify each action against the running admin panel, and that a new administrator can be created by following it.
- [x] 3.5 Remove the Jekyll files, `CNAME` and the old pages. Verify against a list of the old headings that each subject has a new home or was dropped on purpose; conversion tracking, MCP and API text stays until group 5 has replaced it.

## 4. Guide site

- [x] 4.1 Create `ui/docs` with Starlight, the brand's colours, type and logo, a 404 page and the link validator, and add the surface to `ui/DESIGN.md`. Verify the build, that a broken link fails it, contrast in light and dark, keyboard use, and 360px width.
- [x] 4.2 Add the dashboard and API reference links from `env.js`. Verify with tests that they show the configured addresses and are absent without them.
- [x] 4.3 Build its image with nginx, and add it to `.github/images.json` and the local stack. Verify that `/domains/` opens its page, an unknown address answers 404 with the 404 page, and pages are readable without JavaScript.
- [x] 4.4 Build the guide in CI when `ui/docs` changes. Verify on a pull request.

## 5. Guide pages

Check every page against the running dashboard: names of buttons and fields, plan labels, and that the steps work.

- [x] 5.1 Draw the guide's images with agy: how a link works, the DNS records of a domain, the order of routing rules, and from click to conversion. Verify each against the specs, with a text alternative, in light and dark and at 360px.
- [x] 5.2 Take screenshots of the local dashboard with example data for the pages that need them. Verify that they show no real address, email or key, and write down how to retake them.
- [x] 5.3 Write the start page, links with QR codes and previews, and blocked links. Verify by creating, sharing and blocking a link along the pages.
- [x] 5.4 Write the page about own domains. Verify every status and DNS problem it names against the `custom-domain-verification` spec and the dashboard.
- [x] 5.5 Write routing rules and statistics. Verify the order in which rules apply, and that each figure means what `click-analytics-views` says.
- [x] 5.6 Write workspaces and roles, and plans and limits. Verify roles against the API's checks, and plans against `plan-enforcement` and `billing`.
- [ ] 5.7 Write conversion tracking. Verify by installing the snippet on a test page and seeing the conversion.
- [ ] 5.8 Write AI assistants, if remote MCP is available in the hosted service; otherwise leave it out and note that the landing page offers it. Verify by connecting one client.
- [ ] 5.9 Write the API page. Verify each example with a real request.
- [ ] 5.10 Remove the replaced text from `docs/`. Verify that searching the guide's pages finds no link to GitHub, no internal service name and no mention of self-hosting.

## 6. Hosting and release

- [ ] 6.1 Add the kind `pages` to `modules/site` and the `docs` site, name and certificate entry to `platform`. Verify with `terraform test`, and with tests of the address function for a page, a page without the last slash, a file and an unknown address.
- [ ] 6.2 Teach `publish-site.sh` sites of pages. Verify with tests for a first release, a repeated one, a removed page and going back, that apps are published as before, and that other images are refused.
- [ ] 6.3 Check `docs.<domain>` in `release.sh`. Verify with its tests.
- [ ] 6.4 Add the container and `DOCS_HOSTNAME` to both Hetzner setups and their READMEs. Verify with `docker compose config` and by serving the guide through Caddy locally.

## 7. Landing page

- [ ] 7.1 Read the guide's address from `REACT_APP_DOCS_URL`, set it in every environment, point each link at its new page, and remove the Architecture link. Verify with tests for a configured and a missing address.

## 8. Whole system

- [ ] 8.1 Release to `dev`. Verify the guide's address, direct page addresses, the 404 page, search, cache headers, links from the landing page, and that the dashboard, admin panel and landing page still work.
- [ ] 8.2 Release the previous commit to `dev` and come back. Verify that the guide follows both times.

## Workflow follow-up

- Remove the runbook stub once `platform` and `services` are applied in every environment.
- Switch off GitHub Pages in `FlyingCow/shortas` before the product uses shortas.work.
- Archive the change.
