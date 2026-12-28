---
title: Errors and limits
description: Error codes, pages of lists and the number of requests.
---

## Errors

An error has a `code` for your program and a `message` for people:

```json
{ "code": "CONFLICT", "message": "Link 'spring' already exists in this domain" }
```

| Status | Code | Meaning |
|---|---|---|
| 400 | `VALIDATION_ERROR` | Something in the request is wrong. The message names it. |
| 401 | `API_KEY_INVALID` | The key is missing, wrong, expired or revoked |
| 402 | `UPGRADE_REQUIRED` | The Owner's plan doesn't allow it. `entitlement` has the limit's `key`, its `value` and your `usage`. |
| 403 | `API_KEY_READ_ONLY` | The key can only read |
| 403 | `FORBIDDEN` | The role of the key's creator doesn't allow it |
| 403 | `ACCOUNT_SUSPENDED` | The account of the key's creator is suspended. Contact support. |
| 403 | `TERMS_NOT_ACCEPTED` | The key's creator has to open the dashboard and accept the current Terms |
| 404 | `NOT_FOUND` | It doesn't exist in the key's workspace |
| 409 | `CONFLICT` | It exists already, such as a path that is taken |
| 429 | `RATE_LIMIT_EXCEEDED` | Too many requests. Wait as many seconds as the header `Retry-After` says. |
| 500, 502, 503 | | Something failed on our side. Try again later. |

## Lists

Lists come in pages. `page` starts at 1, and `page_size` is 20 unless you ask for more, up to 100. The answer has the entries in `data`, and in `pagination` the number of entries as `total` and of pages as `pages`.

## Number of requests

You can send up to 60 requests at once, and 5 a second after that, which is 300 a minute. All your keys share this allowance. The dashboard and AI assistants have their own, so a busy program doesn't slow them down.

The header `X-RateLimit-Remaining` says how many requests you can send right now.
