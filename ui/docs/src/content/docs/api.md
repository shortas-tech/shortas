---
title: API
description: Manage links from your own programs.
---

The dashboard works through the Shortas API, and your own programs can use the same one: for links, domains, workspaces, conversions and statistics.

:::caution[No API keys yet]
The API accepts the access tokens of signed-in users. They are valid for minutes, and there is no key for a program that runs by itself. If you need one, contact support and tell us what you want to do.
:::

<p data-env-link="REACT_APP_PROXY_API_URL" data-env-path="/swagger-ui/" hidden><a>Open the API reference</a></p>

The reference lists every request with its fields. Requests under `admin` are for our staff and refuse everyone else.

## Requests

Addresses start with `/api/v1`. Send the token with each request, and JSON as the body:

```http
POST /api/v1/routes
Authorization: Bearer YOUR-ACCESS-TOKEN
Content-Type: application/json

{
  "link": "spring",
  "domainId": "ID-OF-YOUR-DOMAIN",
  "dest": "https://example.com/spring-sale"
}
```

The API calls a short link a route, as the dashboard does. You can do what your [role](/workspaces/) allows.

## Lists

Lists of links come in pages. `page` starts at 1, and `pageSize` is 20 unless you ask for more, up to 100. The answer has the links in `data`, and `page`, `pageSize`, `totalCount` and `totalPages` in `pagination`.

## Errors

An error has a `code` for your program and a `message` for people:

```json
{ "code": "RATE_LIMIT_EXCEEDED", "message": "Too many requests. Please try again later." }
```

| Status | Meaning |
|---|---|
| 400 | Something in the request is wrong. The message names it. |
| 401 | The token is missing or no longer valid. |
| 402 | The plan doesn't allow it. `entitlement` names the limit. See [Plans and limits](/plans/). |
| 403 | Your role doesn't allow it, or your account is suspended. With the code `TERMS_NOT_ACCEPTED`, open the dashboard and accept the current Terms. |
| 404 | It doesn't exist, or you can't see it. |
| 409 | It exists already, such as a short link that is taken. |
| 429 | Too many requests. Wait as many seconds as `Retry-After` says. |

You can send up to 60 requests at once, and 5 a second after that, which is 300 a minute. Your open dashboard and your AI assistants use the same allowance.

## Reporting conversions

Conversion events don't go through this API. They have their own address and key: see [Conversion tracking](/conversion-tracking/).
