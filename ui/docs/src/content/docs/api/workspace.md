---
title: Domains and workspace
description: Find domains for new links, and read limits and usage.
---

## `GET /public/v1/domains`

Lists the domains new links can use: the verified ones of the workspace's Owner, and the ones Shortas shares with everyone. It takes `page` and `page_size`, like every [list](/api/errors/#lists).

```sh
curl "$SHORTAS_API/public/v1/domains" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

```json
{
  "data": [{ "domain": "go.example.com", "shared": false }],
  "pagination": { "page": 1, "page_size": 20, "total": 1, "pages": 1 }
}
```

To add a domain, use the dashboard: see [Domains](/domains/).

## `GET /public/v1/workspace`

The workspace's name, and the limits of its Owner's plan with what is used. A `limit` of `null` means unlimited.

```sh
curl "$SHORTAS_API/public/v1/workspace" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

[Getting started](/api/) shows an answer. `limits.routes` tells how many links you can still create. It counts the links in all workspaces of the Owner. The names of the limits are the ones an [error for the plan](/api/errors/) has in `entitlement.key`.
