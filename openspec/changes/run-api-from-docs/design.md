# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- `public_api_routes` runs `headers`, `KeyAuth` and the rate limiter for every request below `/public/v1`. An `OPTIONS` request ends at `KeyAuth` with 401. The dashboard's API sends `Access-Control-Allow-Origin: *` through a separate middleware, `SecurityHeaders`.
- The guide is one static build for all environments. `env.js` tells the pages the API's address, and `env-links.js` fills it in.
- API pages are plain Markdown. Every request has a heading such as "## `GET /public/v1/routes`", and a Rust test compares these headings with the requests that exist. The public API has no OpenAPI description.
- Starlight puts small inline scripts into each page, and its search (Pagefind) uses WebAssembly.

## Goals / Non-Goals

**Goals:**
- The `curl` commands in the Markdown stay the only description of the examples.
- Pages without JavaScript look as they do today.

**Non-Goals:**
- Understanding any `curl` command. Only the form used in the guide has to work.
- Helping with fields and values beyond what the page says.

## Decisions

### 1. Browsers are allowed in the public API's own middleware

`headers` in `public_api/mod.rs` is the outermost step, so it covers every answer, also 401, 404 and 429. It adds:

| Header | Value |
|---|---|
| `Access-Control-Allow-Origin` | `*` |
| `Access-Control-Expose-Headers` | `Retry-After, X-RateLimit-Limit, X-RateLimit-Remaining` |

For `OPTIONS` it answers 204 itself, before `KeyAuth` and the limiter, with `Access-Control-Allow-Methods: GET, POST, PATCH, DELETE`, `Access-Control-Allow-Headers: Authorization, Content-Type` and a max age of a day. `Access-Control-Allow-Credentials` is never sent, so browsers send no cookies.

*Alternatives:* reuse `cors_preflight` and `SecurityHeaders`; they would tie a stable format to the dashboard's, and don't expose the rate limit headers. Allow only the guide's address; this keeps the early failure for keys in web pages, but needs a setting per environment and was decided against. Forward requests through the guide's own address; this needs rules in CloudFront, nginx and Caddy.

### 2. The page's script reads the `curl` commands

`public/run-examples.js`, loaded like `env-links.js`, looks for code blocks with a `curl` command to `$SHORTAS_API/public/v1`. It takes from each the method (`-X`, otherwise `POST` with `-d` and `GET` without), the path with its parameters, and the body. It adds a panel below the block: the fixed method, a field for the path, a field for the body if there is one, a Run button and the answer. The command itself is not changed.

A test takes every such command from the built pages and fails if the script can't read it, or if its method and path don't fit a request heading of the guide. So a new example can't silently lack its Run button.

Without a usable `REACT_APP_PROXY_API_URL` the script does nothing.

*Alternatives:* forms per field need every field described a second time. An explorer such as Scalar needs an OpenAPI description of all 13 requests and brings a large dependency with a look of its own.

### 3. The key

One field at the top of each page with examples, of type password. The key is kept in `sessionStorage`, which belongs to one tab and one site. "Forget key" removes it there and from the field.

*Alternatives:* only in memory would ask again on every page, because each page is loaded anew. `localStorage` keeps the key after the tab is closed.

### 4. Sending a request

- The address is the environment's API plus the edited path. After resolving it, including `..`, its origin must be the API's and its path must begin with `/public/v1/`. Otherwise nothing is sent.
- `fetch` with `credentials: 'omit'` and `redirect: 'error'`, so that the key follows no redirect.
- A body has to be valid JSON before it is sent.
- Run is off while a request is under way, so that a double click doesn't create two links.
- The answer is shown with its status, formatted if it is JSON, and set as text. For 429 the waiting time is shown too. It is announced to screen readers.

### 5. Placeholders and deleting

Placeholders are names that begin with `$`, and `example.com` with everything below it as the value of `domain`. While one is left, Run is off and a line says what to replace, with a link to the page that tells where to find it. Destinations at `example.com` are fine and stay.

`DELETE` asks in the panel itself, with the request's path and the buttons "Delete" and "Cancel". A browser dialog can't be styled and is easily dismissed by habit.

### 6. Content security policy

The page now handles a secret, so foreign scripts must not run in it. A small build step of our own (`script-policy.mjs`) writes the policy into each finished page as a `meta` element, before the first script, with hashes of the page's inline scripts:

- `script-src`: own files, the hashes, and `'wasm-unsafe-eval'` for the search.
- `object-src 'none'` and `base-uri 'self'`.
- Styles stay unrestricted, because code blocks use style attributes.

A test compares the inline scripts of every built page with the hashes, because a missing one would break the theme switch or the menu.

The policy doesn't limit where requests may go. That needs the API's address, which the build doesn't know.

*Alternatives:* Astro's own `security.csp` hashes only the scripts it bundles, not the inline ones of Starlight, and puts the policy after the first of them. A header from nginx and CloudFront. It could name the API's address, but the hashes change with each build and would have to be carried into Terraform.

## Risks / Trade-offs

- [Customers put keys into public web pages, and it works] → The guide warns clearly, read-only is the default for new keys, and a key reaches one workspace. A key limited to sites and requests could follow if customers ask for browser use.
- [Allowing browsers can't be taken back without breaking customers] → Accepted: it is part of the stable format from now on.
- [Readers change real links by accident] → A note at the key field, a read-only key recommended, and a question before deleting.
- [Someone with access to the tab can read the key] → It is hidden, gone with the tab, and can be forgotten.
- [An update of Starlight adds a script that the policy blocks] → The test of decision 6 fails in CI.

## Migration Plan

Deploy the API before the guide, or together. With an older API, running an example shows that the API can't be reached. Going back is a release of the earlier commit; there is no data to change.
