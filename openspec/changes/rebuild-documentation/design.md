# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- The dashboard, admin panel and landing page are images built from `.github/images.json`. Hetzner runs the images behind Caddy. On AWS, `publish-site.sh` copies the files out of the image to S3 behind CloudFront.
- That path is made for single-page apps:
  - `modules/site/pages.js` answers every address without a file extension with `/index.html`.
  - `publish-site.sh` refuses an image without `asset-manifest.json` and `static/`, treats only the root `index.html` as a page that must not be cached, and removes old files only below `static/`.
- One image serves all environments. What differs comes from `env.js`, written by Terraform on AWS and by the image's entrypoint elsewhere.
- `docs/deployment/aws-runbook.md` and `aws-settings.md` are read by Terraform tests, which depend on their headings and tables. Alarms link to the runbook on `main`.
- `ui/DESIGN.md` allows only React and plain CSS on every surface.

## Goals / Non-Goals

**Goals:**
- Each fact has one home, and each page has one kind of reader.
- The internal docs and the guide can be merged separately, and each is useful alone.

**Non-Goals:**
- One set of pages for customers and developers.
- A guide per product version, or translations.
- Generating guide pages from specs or code.

## Decisions

### 1. Two places, by reader

| Place | Reader | Contents |
|---|---|---|
| `ui/docs` → `docs.<domain>` | Customers | How to do things in the product |
| `docs/develop/` | Developers | Local setup, architecture, click journey, how to change things |
| `docs/operate/` | Operators, administrators | Deployment targets, AWS settings, AWS runbook, admin panel |
| `README.md` files | Whoever opens that directory | Build, run and configure that directory |
| Swagger | API users | Endpoints and fields |

`docs/README.md` is the index of the internal docs. The steps to create an environment stay in `infra/*/README.md`.

*Alternative:* one site with three sections. It keeps the mixture that made the current docs grow, and shows operators' pages to customers.

### 2. Astro Starlight for the guide

Pages are Markdown and the output is plain HTML. Navigation, dark mode and a search that runs in the browser are included. `starlight-links-validator` fails the build on a broken internal link. Versions are pinned in the lockfile. Astro needs Node 22, so the image and CI use it; the other sites stay on Node 20.

*Alternatives:* Jekyll has no search or link check. Docusaurus and VitePress work too, but ship a client-side app for what is static text. React pages in `ui/landing` need routing and rendering on the server to be readable by search engines.

The theme uses the colours, type and logo of `ui/DESIGN.md` through Starlight's CSS variables, without replacing its components. `ui/DESIGN.md` gets a section for this fourth surface and the exception to "React and plain CSS".

### 3. Pages of the guide

| Page | Main sources |
|---|---|
| Start: your first link | `routes-page` |
| Links: QR codes, previews | `link-previews`, route form |
| Your own domain | `custom-domain-verification`, `custom-domain-tls` |
| Routing rules | `routing-variants`, conditions editor |
| Statistics | `click-analytics-views`, `traffic-sources`, `visitor-devices` |
| Conversion tracking | `conversion-*`, `docs/api/conversion-tracking.md` |
| Workspaces and roles | `workspace-invitations`, `personal-workspace` |
| Plans and limits | `plan-enforcement`, `plan-entitlements`, `billing` |
| Blocked links | `route-safety`, `route-blocking` |
| AI assistants | `mcp-server`, `docs/api/mcp.md` |
| API | `docs/api/index.md`, Swagger |

Each page starts with what the reader can do after it, then steps, then problems and their fixes. Words and buttons are checked against the running dashboard, not only the specs. About 600 words is the aim; a page that needs more is a sign of two subjects.

The API page covers signing in, errors, lists and limits, and links to the generated reference. That reference also shows administrator endpoints; they refuse everyone else, and hiding them is a separate change.

### 4. Addresses come from the environment

The guide is one build for all environments, so pages hold no addresses. The two places that need one, the link to the dashboard and the link to the API reference, read `env.js`; without it they are not shown. For the MCP address and conversion snippets, pages send the reader to the dashboard, which already shows them filled in. There is no sitemap or canonical address, because both need a fixed domain at build time.

*Alternative:* one build per environment. It would break "the same image everywhere".

The landing page reads the guide's address from a new setting, `REACT_APP_DOCS_URL`, like its other addresses.

### 5. Hosting a site of real pages

- **`modules/site`** gets a `kind`: `app` (today's behaviour, the default) or `pages`. For `pages`, the CloudFront function maps `/domains/` to `/domains/index.html` and redirects `/domains` to `/domains/`. A missing file is answered with the site's `404.html` and status 404.
- **`publish-site.sh`** gets the same distinction, detected from the image: `asset-manifest.json` means an app, a `404.html` means pages, anything else is refused. For pages:
  - files under `_astro/` have hashed names and are cached for a year; all others, including the search index, are not cached without asking.
  - hashed files are uploaded first and HTML last.
  - HTML files that the new version lacks are removed at once, so going back a version works. Hashed files are removed after 30 days, like today.
- **Hetzner:** a `docs` container and a `DOCS_HOSTNAME` in both Caddy files.
- **Local:** port 3004 in the local stack.

`release.sh` checks `https://docs.<domain>/` after a release.

### 6. Moving the internal docs

`docs/deployment/*` moves to `docs/operate/`, the rest to `docs/develop/`. The same pull request changes every mention: Terraform tests and alarm links, workflow path filters, config comments and READMEs. The headings of the runbook and the tables of the settings page keep their form.

Alarms that already exist link to the old runbook path until `platform` and `services` are applied again. A stub that points to the new path stays at the old one until then.

Pages are written from the code and configuration. The old text is a checklist of what must not be lost. The uncommitted link fixes on the branch `docs/links-on-github` are the start of this work.

### 7. Keeping it right

- A script checks relative links and headings in all tracked Markdown outside `openspec/`, and runs in CI for every pull request. It refuses links that start with `/`, which work on a site but not on GitHub.
- CI builds the guide on every pull request that touches `ui/docs`.
- There are no word limits in CI. `docs/README.md` states the one-home rule and where new text belongs.

### 8. Images

No diagram is drawn with text characters, in the docs, the READMEs or the guide. File trees become tables.

**Replaced today:** six text diagrams, which become four images, because the README and the home page repeat a smaller version of the architecture.

| Image | Replaces | Kept in |
|---|---|---|
| System overview: click path and management path | `README.md`, `docs/index.md`, `docs/architecture/index.md` | `docs/images/` |
| Custom domain and certificate | `docs/architecture/index.md` | `docs/images/` |
| Hetzner hosts | `infra/hetzner/README.md` | `docs/images/` |
| Notification delivery and retries | `workers/notification-worker/README.md` | `docs/images/` |

The click journey and the AWS diagram move to `docs/images/` too. The guide gets new drawings, kept in `ui/docs`: how a link works, the DNS records of a domain, the order of routing rules, and from click to conversion.

**How they are made:** with the `agy-explore` skill, one folder per image outside the repository.

- The brief holds facts checked against the code, `ui/DESIGN.md` and the logo. agy sends what it reads to an outside provider, so it gets no source code, settings, addresses or secrets.
- The result is one SVG file with its text as text: a `title` and `desc`, no script, nothing loaded from outside, system fonts as fallback because GitHub loads none, and an opaque light background so it reads in GitHub's dark theme.
- Each image is compared with the code, looked at in the sizes it is shown in, and sent back at most twice. What is still wrong is then fixed by hand in the SVG.
- `docs/README.md` says how to change an image: edit the SVG for a word, and use agy for a new layout.

agy draws diagrams only. Pictures of the dashboard are screenshots of the local stack with seeded example data, because a drawn one would show a product that doesn't exist.

The check of decision 7 also refuses code blocks that draw boxes or arrows from characters.

*Alternatives:* Mermaid shows on GitHub and is easier to change, but gives little control over layout and doesn't match the brand. PNG can't be edited or searched, and blurs when enlarged. The interactive click journey keeps its PNG picture, because it is a page and not an image.

## Risks / Trade-offs

- [An image goes stale, and its text isn't found when code is renamed] → SVG text can be searched. An image holds names and relations only; ports, limits and settings stay in tables.
- [agy draws something that isn't true] → Every label and arrow is checked against the code before the image is committed.

- [Remote MCP is off on AWS, because its clients can't register with Cognito, while the landing page offers AI assistants with Pro] → The page is published only in the state that is true for the hosted service. If MCP is still off at launch, leave out the page and its links, and raise the landing page's claim.
- [The guide goes stale like the last docs] → Released with the product, short pages, no duplicated reference. Nothing checks wording automatically: a change to the dashboard must update the guide in the same pull request.
- [Replacing the AWS certificate interrupts the sites] → It is created before the old one is removed. Try it in `dev` first.
- [Changes to `publish-site.sh` break the other sites] → Apps keep their code path, and its tests cover both kinds.
- [A second toolchain and new dependencies] → Kept inside `ui/docs`; nothing else imports it.
- [Internal docs are public with the repository] → As today. No secrets, addresses of live systems or customer data in them.

## Migration Plan

1. Merge the internal docs with the moved paths and the link check. This also repairs the links on `main`.
2. Apply `platform` and `services` in each environment, then remove the runbook stub.
3. Merge the guide and its hosting. In `dev`: apply `platform`, release, and check the guide.
4. Set the landing page's `REACT_APP_DOCS_URL` in the same release as the guide, never before it.
5. `prod` follows the same way.

**Going back:** release the earlier commit. The guide has no data, and its hosting can stay in place.

## Open Questions

- **When does the old site go?** shortas.work is published from `FlyingCow/shortas`. If the product launches on that domain, GitHub Pages must be switched off there first. The domain is a setting, so nothing here depends on it.
