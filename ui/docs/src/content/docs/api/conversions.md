---
title: Conversions
description: Read conversions and their figures with the API.
---

These requests read what you set up under [Conversion tracking](/conversion-tracking/). They never return a conversion's secret key. To create or change conversions, use the dashboard.

## `GET /public/v1/conversions`

Lists the workspace's conversions in [pages](/api/errors/#lists), with `page` and `page_size`.

```sh
curl "$SHORTAS_API/public/v1/conversions" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

```json
{
  "data": [
    {
      "id": "9a3d2c64-5b1f-4a0e-9c3e-0a5b7f1d2e33",
      "name": "Purchase",
      "status": "active",
      "suspended_by_plan": false,
      "currency": "EUR",
      "window_days": 30,
      "counting": "every",
      "domain": "go.example.com",
      "steps": [{ "key": "purchase", "name": "Purchase", "default_value": null }],
      "route_ids": null
    }
  ],
  "pagination": { "page": 1, "page_size": 20, "total": 1, "pages": 1 }
}
```

| Field | Meaning |
|---|---|
| `status` | `draft`, `activating`, `active`, `paused` or `archived` |
| `window_days` | How many days after a click a conversion still counts |
| `counting` | `every` event, or `once_per_click` |
| `steps` | The steps in order. The last one is the conversion. |
| `route_ids` | The links it covers, or `null` for all links of the workspace |

## `GET /public/v1/conversions/{id}`

Reads one conversion, with the same fields.

```sh
curl "$SHORTAS_API/public/v1/conversions/$CONVERSION_ID" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

## `GET /public/v1/conversions/{id}/stats/summary`

The key figures of a period. It takes `from`, `to` and `route_id` like [Statistics](/api/statistics/).

```sh
curl "$SHORTAS_API/public/v1/conversions/$CONVERSION_ID/stats/summary?from=2026-03-01&to=2026-03-31" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

```json
{
  "from": "2026-03-01",
  "to": "2026-03-31",
  "conversions": 8,
  "clicks": 200,
  "converting_clicks": 8,
  "conversion_rate": 0.04,
  "revenue": [
    { "currency": "EUR", "conversions": 8, "net_revenue": "100", "average_value": "12.5" }
  ]
}
```

`conversion_rate` is the share of clicks that converted: 0.04 is 4%. It is `null` without clicks. Revenue is less refunds, separate for each currency, and written as text so that no digits are lost.
