# landing

The public marketing site (React). It links to the customer guide (`ui/docs`).

## Run

```bash
npm install
npm start          # port 3000, or the next free one; PORT sets another
npm test
npm run lint
npm run build      # also checks the types
```

In the full compose stack it is served by nginx on port 3002.

## Configuration

The container writes these into `env.js` at startup; `npm start` reads them from the build-time environment instead.

| Variable | Default | Used for |
| --- | --- | --- |
| `REACT_APP_DASHBOARD_URL` | `http://localhost:3000` | "Log in", "Start free" (at `/signup`), "Connect an assistant" and the Free, Pro and Agency pricing buttons |
| `REACT_APP_SALES_EMAIL` | `sales@shortas.com` | "Contact sales" and the footer contact |
| `REACT_APP_DOCS_URL` | none | Links to the customer guide. Without it they are left out |
| `REACT_APP_GA_MEASUREMENT_ID` | none | Google Analytics and the banner that asks for consent. Without an ID, and with the template `G-XXXXXXXXXX`, there is neither. See [Analytics](../../docs/operate/deployment.md#analytics) |

## Policy pages

Terms, privacy policy, cookie policy and data processing agreement are Markdown files in `legal/`, built into pages that need no script. The company's details are in `legal/company.json`, and the texts use them as `{{company.name}}`.

Each file starts with:

| Field | Meaning |
| --- | --- |
| `title`, `label` | The heading, and the short name in links |
| `version` | The date from which the text applies, like `2027-01-15` |
| `updated` | Optional: the date of a correction that doesn't change the meaning |
| `published` | `true` builds the page and links to it from the footer |

`npm start` and the local Docker stack also show drafts, at `/terms/`, `/privacy/`, `/cookies/` and `/dpa/`. Every image has a second build with the drafts, which is served only when the container gets `LEGAL_DRAFTS=true`. The build fails if a published page still contains `[TODO`, has no date, or if the company details are marked `"template": true`.

**There is no company yet.** "Shortas Ltd" is a stand-in. Replace it and remove `template` only once a company is registered.

To replace the Terms, first keep the old text as `legal/terms/<its version>.md`, with the company's details written out instead of `{{…}}`. It is then shown at `/terms/<its version>/`. How to ask users to accept the new version is in [Deployment](../../docs/operate/deployment.md#terms-and-policies).

## Links and addresses

The guide's pages it links to are in `src/config/links.ts`. A link to a page that is still a draft is left out. The page's own address, `https://shortas.com/`, is fixed in `index.html`, because link preview crawlers don't run `env.js`.
