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
| `REACT_APP_DASHBOARD_URL` | `http://localhost:3000` | "Start free", "Connect an assistant" and the Free and Pro pricing buttons |
| `REACT_APP_SALES_EMAIL` | `sales@shortas.com` | "Contact sales" and the footer contact |
| `REACT_APP_DOCS_URL` | none | Links to the customer guide. Without it they are left out |

The guide's pages it links to are in `src/config/links.ts`. A link to a page that is still a draft is left out. The page's own address, `https://shortas.com/`, is fixed in `index.html`, because link preview crawlers don't run `env.js`.
