# Proposal

## Why

A developer who reads the API section of the guide has to leave it, set up a terminal and copy commands before seeing a first answer. The examples could run where they are read. They can't today, because the public API refuses browsers from every other site, including our own guide.

## What Changes

- **Public API:** `/public/v1` can be called from web pages of any site. This becomes part of its stable format. Until now it was refused on purpose, so that a key put in a web page fails during development. Rebrandly and Bitly allow it too, and a stolen key works outside browsers anyway.
- **Guide:** each `curl` example that calls the public API can be run on the page. The reader enters a key once, can edit the path, the parameters and the body, and sees the real answer below the example.
- **Keys in the guide:** a key stays in the browser tab, is sent only to the API of the same environment, and can be forgotten with one click.
- **Real data:** there is no sandbox. The guide says that requests change real links, and deleting asks first.
- **Advice on keys:** the guide no longer says that browsers can't use the API. It warns more clearly against keys in public web pages and apps, because nothing stops that mistake any more.

Out of scope:
- The dashboard's API, the administration API and the MCP server. Their rules for browsers stay as they are.
- Forms with one field per parameter, and a generated description (OpenAPI) of the public API.
- Keys limited to certain sites or requests, a sandbox, and test keys.
- Running requests with the reader's dashboard sign-in instead of a key.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `public-api`: web pages of any site can call it and read its answers, including errors.
- `customer-guide`: examples can be run with the reader's own key; how the guide treats that key; the advice on safe use of keys.

## Impact

- **API** (`api/src/presentation/public_api`): the headers of answers, preflight requests, and the test that expects browsers to be refused.
- **Guide** (`ui/docs`): a script and styles for running examples, a content security policy, the pages of the API section, and tests. No new dependency.
- **Docs:** `docs/develop/management-api.md`, `ui/docs/README.md`, `ui/DESIGN.md`.
- **Hosting:** nothing. The guide already knows its environment's API address.
