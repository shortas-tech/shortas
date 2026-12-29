# Tasks

## 1. Public API

- [x] 1.1 Answer preflight requests and add the headers of design decision 1 in the public API's `headers` step, and correct the comment that says there is no CORS. Replace the test `browsers_on_other_sites_get_no_permission`. Verify with tests: the headers are on 200, 400, 401, 404 and 429; a preflight without a key is 204 for every request and leaves the allowance unchanged; no answer allows credentials; the headers of `/api/v1` and `/mcp` are the same as before.
- [x] 1.2 Correct the sentence about CORS in `docs/develop/management-api.md`. Verify with the docs check.

## 2. Running examples in the guide

- [x] 2.1 Write the part of `public/run-examples.js` that reads a `curl` command. Verify with unit tests, and with the test of design decision 2 over all built pages; check that it fails for an example the script can't read.
- [x] 2.2 Add the key field and the panels: editing, sending and showing the answer, as in design decisions 3 and 4. Verify with tests: the key goes only to the API's address, also with `..`, `//` or another host in the path; it survives a change of page and is gone after "Forget key"; invalid JSON is not sent; markup in an answer is shown as text; nothing is added without an API address.
- [x] 2.3 Add placeholders and the question before deleting, as in design decision 5. Verify with tests for `$ROUTE_ID`, `$CONVERSION_ID`, `go.example.com` as a domain and as a destination, and for confirming and cancelling.
- [x] 2.4 Style the panel after `ui/DESIGN.md` and add it there. Verify in light and dark, at 360px width, by keyboard only, and that the page is unchanged without JavaScript.
- [x] 2.5 Add the content security policy of design decision 6 with its test. Verify in a browser that the theme switch, the menu, the search, the copy buttons and `env.js` work without errors in the console, and that an added inline script is blocked.
- [x] 2.6 Describe in `ui/docs/README.md` how an example has to be written so that it can be run. Verify by adding an example along these lines.

## 3. Text of the guide

- [x] 3.1 Explain running examples on the first API page: which key to create, that requests work on real data and count towards the allowance. Verify by following the page with a new account on Pro.
- [x] 3.2 Rewrite the advice in `api/keys.md` along the changed requirement "Safe use of keys", without the sentence that browsers can't use the API. Verify that no page still says so, and that the guide's build and tests pass.

## 4. Together

- [x] 4.1 On the local stack, with a temporary account, run every example of the API section in a browser: with a key that can write, a read-only key, an expired key and no key. Create, edit and delete a link this way. Verify each answer against the same `curl` command.
- [x] 4.2 Run the tests of the API and the guide, the docs check, and `openspec validate run-api-from-docs --strict`. Verify that everything passes.
