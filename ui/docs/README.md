# Customer guide

The public guide for customers of the hosted service, built with [Astro Starlight](https://starlight.astro.build). It is released with the product, so change it in the same pull request as the behaviour it describes.

```bash
npm ci
npm start       # http://localhost:3004
npm run build   # also fails on broken links
npm test        # needs a build
```

Needs Node 22.23.4 or later. In the local stack it runs at `http://localhost:3004`.

## Writing

- Pages are in `src/content/docs`. Each says what the reader can do, the steps, and what to do when it fails, in about 600 words.
- Use the names shown in the dashboard, and try every step there.
- Leave out self-hosting, internal services and what only administrators can do. `npm test` looks for them.
- Pages hold no address of an environment: all of them get the same build. The links to the dashboard, the API reference and the policies are filled in from `env.js` (`REACT_APP_DASHBOARD_URL`, `REACT_APP_PROXY_API_URL`, `REACT_APP_LANDING_URL`), and hidden without it.
- A page with `draft: true` is left out of the build.

## Examples of the API

Readers can run every `curl` command for the public API on its page. `public/run-examples.js` reads method, path and body from the command, so write it like the others:

```sh
curl -X PATCH "$SHORTAS_API/public/v1/routes/$ROUTE_ID" \
  -H "Authorization: Bearer $SHORTAS_KEY" \
  -H "Content-Type: application/json" \
  -d '{ "tags": ["newsletter"] }'
```

- Only `-X`, `-H` and `-d` are known, with these two headers and a body of JSON. `npm test` names a command that can't be run, or whose request no heading describes.
- Write an ID the reader has to fill in as `$ROUTE_ID` or `$CONVERSION_ID`, and a domain as `go.example.com`. The example can't be run until they are replaced. For another placeholder, add its hint to `PLACEHOLDERS`.
- To try it, build the guide and serve it with an `env.js` that has the API's address, as the local stack does. `npm start` has none, so it shows no panels.

Because readers enter keys, only the guide's own scripts may run. `script-policy.mjs` writes that rule into every page of a build.

## Pictures

Diagrams are drawn as SVG on white, 400 wide, so they can be read on a phone. The text alternative says the same as the picture.

Pictures of the dashboard are screenshots with example data. To take them again:

1. Start the local stack and register an account for this, such as `alex@example.com`.
2. Put it on the Pro plan in the admin panel.
3. Run the script once. It adds a workspace, domains, links and clicks to that account. The first run can stop at `new-link`, because the domain isn't verified.
4. Mark the example domain as verified, which DNS can't do for `example.com`:

   ```sql
   UPDATE route_domains SET verification_status = 'Verified' WHERE name = 'go.example.com';
   ```

5. Start the domain verifier with `APP__DNS__TARGET_NAME=domains.example.net`, and the API with a Polar product for each paid plan. Without these, `domain-records` shows no CNAME and `plan` has no upgrade button.
6. Run it again, for all pictures or only those you name. Look at each before you commit it: no real address, email or key may be in it.

```bash
GUIDE_USER=alex@example.com GUIDE_PASSWORD=… node screenshots/take.mjs [name …]
```
