---
title: Routes
description: List, create, edit and delete short links with the API.
---

A route is a short link, as in the dashboard. These requests need a key that can write, except for listing and reading.

## The fields of a route

| Field | Meaning |
|---|---|
| `id` | Identifies the link in other requests |
| `short_url` | The address to share |
| `domain`, `path` | The two parts of the short URL. They can't be changed later. |
| `destination` | Where the link leads |
| `tags` | A list of words to organize links |
| `rules` | Other destinations for some visitors. See [Rules](#rules). |
| `routing` | Only present, as `other`, when the dashboard set up something that rules can't express. `rules` is empty then and can't be changed here. |
| `status` | `active`, or `blocked` after a [safety check](/blocked-links/), with `blocked_reason` if one is known |
| `suspended_by_plan` | `true` when the plan allows fewer links. See [Plans and limits](/plans/). |

## `GET /public/v1/routes`

Lists the workspace's links in [pages](/api/errors/#lists).

| Parameter | Meaning |
|---|---|
| `search` | Only links with this text in the path or destination |
| `status` | `active` or `blocked` |
| `page`, `page_size` | Which page, and how many links on it: 20, or up to 100 |

```sh
curl "$SHORTAS_API/public/v1/routes?search=spring&page_size=50" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

```json
{
  "data": [
    {
      "id": "5f0c1b1e-7a56-4f4b-8f0e-2f7f3a0c9d11",
      "short_url": "https://go.example.com/spring",
      "domain": "go.example.com",
      "path": "spring",
      "destination": "https://example.com/spring-sale",
      "tags": ["newsletter"],
      "rules": [],
      "status": "active",
      "suspended_by_plan": false
    }
  ],
  "pagination": { "page": 1, "page_size": 50, "total": 1, "pages": 1 }
}
```

## `POST /public/v1/routes`

Creates a link and answers 201 with it.

| Field | Meaning |
|---|---|
| `destination` | Required. A full address with `https://` or `http://`. |
| `domain` | Required. The host name of one of the [domains you can use](/api/workspace/). |
| `path` | The part after the domain. Without it, we generate one. |
| `tags`, `rules` | Optional |

```sh
curl "$SHORTAS_API/public/v1/routes" \
  -H "Authorization: Bearer $SHORTAS_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "destination": "https://example.com/spring-sale",
    "domain": "go.example.com",
    "path": "spring",
    "tags": ["newsletter"]
  }'
```

If the path is taken, the answer is 409. Give your own path when your program repeats failed requests: then a second attempt can't create the link twice.

## `POST /public/v1/routes/bulk`

Creates up to 100 links at once, with the same fields except `rules`. Either all of them are created or none.

```sh
curl "$SHORTAS_API/public/v1/routes/bulk" \
  -H "Authorization: Bearer $SHORTAS_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "routes": [
      { "destination": "https://example.com/a", "domain": "go.example.com", "path": "sale-a" },
      { "destination": "https://example.com/b", "domain": "go.example.com" }
    ]
  }'
```

The answer has the new links in `data`, in the same order. If some can't be created, `entries` names each of them by its position, counted from 0:

```json
{
  "code": "VALIDATION_ERROR",
  "message": "1 of the links cannot be created, so none was. Fix the entries listed by index and try again.",
  "entries": [
    { "index": 0, "code": "CONFLICT", "message": "Link 'sale-a' already exists on go.example.com" }
  ]
}
```

## `GET /public/v1/routes/{id}`

Reads one link.

```sh
curl "$SHORTAS_API/public/v1/routes/$ROUTE_ID" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

## `PATCH /public/v1/routes/{id}`

Changes the fields you send: `destination`, `tags` or `rules`. The others stay as they are. New tags or rules replace all current ones, and an empty list removes them.

```sh
curl -X PATCH "$SHORTAS_API/public/v1/routes/$ROUTE_ID" \
  -H "Authorization: Bearer $SHORTAS_KEY" \
  -H "Content-Type: application/json" \
  -d '{ "destination": "https://example.com/summer-sale" }'
```

## `DELETE /public/v1/routes/{id}`

Deletes a link. It stops redirecting, and this can't be undone. The answer is 204 without a body.

```sh
curl -X DELETE "$SHORTAS_API/public/v1/routes/$ROUTE_ID" \
  -H "Authorization: Bearer $SHORTAS_KEY"
```

## Rules

A rule sends some visitors to another destination. A link has up to 20. We check them in order: the first one that matches decides, and visitors that match none go to the link's own `destination`.

```json
{
  "rules": [
    { "operating_systems": ["iOS"], "destination": "https://example.com/ios" },
    { "countries": ["DE", "AT"], "days_of_week": ["saturday", "sunday"], "destination": "https://example.com/de" }
  ]
}
```

Each rule has a `destination` and at least one of these. If it has several, all of them must match.

| Field | Values |
|---|---|
| `countries` | Two-letter codes, such as `DE` or `GB` |
| `languages` | Two-letter codes of the browser's language, such as `en` |
| `operating_systems` | Such as `iOS`, `Android`, `Windows`, `macOS` |
| `browsers` | Such as `Chrome`, `Safari`, `Firefox`, `Edge` |
| `devices` | `Desktop`, `Mobile`, `Tablet`, or a model such as `iPhone` |
| `days_of_week` | `monday` to `sunday`, in UTC |
| `days_of_month` | 1 to 31, in UTC |
| `dates` | Days such as `2026-12-24`, in UTC |
| `percent` | A share from 1 to 99 of the visitors that reach this rule |

[Routing rules](/routing-rules/) explains them with examples.
