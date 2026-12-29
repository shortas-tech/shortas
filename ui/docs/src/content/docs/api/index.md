---
title: Getting started
description: Use Shortas from your own programs.
---

With an API key, your own programs can create and change links, and read statistics and conversions. The API is part of the Pro and Agency plans. The plan of the workspace's Owner counts, whoever created the key.

## Your first request

1. Open **API keys** in the dashboard, choose the workspace at the top, and create a key. Read-only is enough for this example.
2. Copy the key. It is shown only once.
3. Put the address of the API and your key into two variables. The examples in this guide use them.

<p>The address of the API: <strong data-env-text="REACT_APP_PROXY_API_URL">see the page API keys in the dashboard</strong></p>
<p data-env-link="REACT_APP_DASHBOARD_URL" data-env-path="/api-keys" hidden><a>Open API keys</a></p>

```sh
export SHORTAS_API="THE-ADDRESS-OF-THE-API"
export SHORTAS_KEY="YOUR-KEY"

curl "$SHORTAS_API/public/v1/workspace" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

The answer describes the workspace of your key:

```json
{
  "id": "0b7f0f4e-6a0e-4c55-9d5c-6f1f2f6f7a10",
  "name": "Personal",
  "suspended_by_plan": false,
  "limits": {
    "routes": { "limit": 1000, "used": 42 },
    "monthly_clicks": { "limit": 100000, "used": 1830, "resets_at": "2027-01-01T00:00:00Z" },
    "workspace_members": { "limit": 10, "used": 2 }
  },
  "features": { "conversions": true }
}
```

## Run the examples here

You don't need a terminal to try the API. Enter your key at the top of a page of this section, and choose **Run** below an example. You can change the path, the parameters and the body first. The answer appears below.

- Create a key for this that is read-only and has a last day. You need one that can write only to create, change or delete links.
- There is no test mode: the examples work with the real links of your workspace, and each run counts towards the [number of requests](/api/errors/#number-of-requests) you can send.
- The key stays in the browser tab until you close it or choose **Forget key**. This guide sends it only to the API.

## How requests work

- Send the key as `Authorization: Bearer` with every request.
- A key works in one workspace. No request names a workspace, because the key decides it.
- Bodies and answers are JSON. Dates are days in UTC, such as `2026-12-01`.
- A field or parameter that the API doesn't know is refused, so that you notice a typing mistake.

## What stays the same

Your programs can rely on the requests and fields in this guide. We may add requests, and fields to answers, so ignore fields you don't know. A change that would break programs gets a new address, such as `/public/v2`.

## All requests

| Subject | Requests |
|---|---|
| [Routes](/api/routes/), the short links | List, create, create many, read, edit, delete |
| [Statistics](/api/statistics/) | Clicks per day, and by country, device, browser, source or link |
| [Conversions](/api/conversions/) | List, read, key figures |
| [Domains and workspace](/api/workspace/) | Domains for new links, limits and usage |

To report conversion events, use the address and key of the conversion instead: see [Conversion tracking](/conversion-tracking/).
