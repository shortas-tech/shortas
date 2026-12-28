---
title: Statistics
description: Read clicks with the API.
---

Statistics are counted figures, the same as in the dashboard. The API doesn't return single clicks or anything about single visitors.

Both requests take these parameters:

| Parameter | Meaning |
|---|---|
| `from`, `to` | First and last day, in UTC. Without them, the last 30 days. At most 366 days. |
| `routeId` | Only this link. Without it, all links of the workspace. |

If the workspace's Owner is over the monthly click limit, the answer is 402. Your links keep working: see [Plans and limits](/plans/).

## `GET /public/v1/stats/summary`

Total, unique and bot clicks, for the period and for each day in it.

```sh
curl "$SHORTAS_API/public/v1/stats/summary?from=2026-12-01&to=2026-12-02" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

```json
{
  "from": "2026-12-01",
  "to": "2026-12-02",
  "totalClicks": 40,
  "uniqueClicks": 31,
  "botClicks": 2,
  "daily": [
    { "date": "2026-12-01", "totalClicks": 40, "uniqueClicks": 31, "botClicks": 2 },
    { "date": "2026-12-02", "totalClicks": 0, "uniqueClicks": 0, "botClicks": 0 }
  ]
}
```

[Statistics](/statistics/) explains what counts as a unique click.

## `GET /public/v1/stats/{breakdown}`

Clicks by one property, most first. `{breakdown}` is one of these:

| Breakdown | `name` in the answer |
|---|---|
| `geographic` | The two-letter code of the country |
| `devices` | The device, such as `iPhone` or `Mac`, or `Other` when it is not known |
| `browsers` | The browser, such as `Chrome` or `Mobile Safari` |
| `sources` | The site or app that led to the link, or `direct` |
| `route-performance` | Instead of a name, the link's `id` and `shortUrl` |

`limit` sets how many you get: 10, or up to 100.

```sh
curl "$SHORTAS_API/public/v1/stats/geographic?limit=3" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

```json
{
  "from": "2026-11-29",
  "to": "2026-12-28",
  "data": [
    { "name": "DE", "clicks": 28 },
    { "name": "FR", "clicks": 12 }
  ]
}
```
