---
title: Conversion tracking
description: See which links bring in sign-ups, orders and revenue.
---

:::note[Pro and Agency]
Conversion tracking is part of the Pro and Agency plans. In a workspace, the plan of its Owner counts.
:::

A conversion is something you want visitors to do, such as signing up or buying. Your site reports it to Shortas, and Shortas credits the link that brought the visitor.

![A visitor clicks your short link, and Shortas adds a click ID to the address of the destination. Your site opens, and the script from Shortas remembers the click ID in a cookie of your site. The visitor buys something, and your site reports it together with the click ID. Shortas connects the purchase to the click and shows it under that link, with its revenue.](../../assets/click-to-conversion.svg)

## Set it up

You need to be Owner or Admin of the workspace, and to be able to change the pages of your site.

1. Open **Conversions** and choose **New Conversion**.
2. Enter a **Name**, choose the **Short domain** and the **Currency**, and set the **Attribution window**: how many days after a click a conversion still counts for it, 1 to 90.
3. Under **Steps**, add what a visitor goes through, in order, such as `cart` and `purchase`. The last step is the conversion.
4. Under **Counting**, choose **Every conversion** for orders, or **Once per click** for sign-ups.
5. Choose **Create**, and copy the secret key. It is shown only once.
6. Open **Install** and copy the script into the page the links lead to and every page that reports a step. The dashboard fills in your domain and key.
7. Call each step when it happens. **Install** shows the calls. With a value and an order number, it looks like this:

```js
shortas.track("YOUR-PUBLIC-KEY", "purchase", { value: 49.90, currency: "EUR", external_id: "order-1042" });
```

8. Choose **Send test event**. It appears under **Events**, marked as a test, and isn't counted.
9. Choose **Activate**. From then on, the links add `shortas_cid` to their destination's address.

`external_id` is your own number for the event. Reporting the same one twice counts once.

## Report from your server

Reports from a page can be stopped by ad blockers, or faked. Safari may delete the cookie after 7 days or less. When values matter, let your server report the step:

1. Read the click ID in the page with `shortas.clickId("YOUR-PUBLIC-KEY")` and send it along with the form or order.
2. Send the event from your server with the secret key. **Install** has the request ready to copy, and one for refunds.
3. Turn on **Accept values only from servers** in the conversion.

Never put the secret key into a page or an app. If it leaks, choose **Rotate secret key**.

## Ask for consent

If your visitors must agree first, add `data-consent="required"` to the script element. It then stores and sends nothing until you call `shortas.consent(true)`. Whether you need consent is for you to decide.

## If something doesn't work

**Events** lists what arrived, and the reason when something didn't count.

| What you see | What to do |
|---|---|
| Nothing arrives | Check that the script is on the page, and that the conversion is active. |
| "The short domain has no valid certificate" | It is issued soon after the domain is verified. Try again in a few minutes. |
| Origin is not allowed | Add your site under **Allowed origins**. |
| No click ID | The visitor didn't come through a link, or the page they landed on has no script. |
| Click not found | The click isn't stored yet. The event is checked again for 72 hours. |
| A second purchase is missing | With **Once per click**, only the first one of a click counts, and the others aren't listed. Choose **Every conversion** for orders. |
| After the attribution window | The conversion came later than the days you set. |
| Route is not covered | The conversion covers only chosen routes. Add this one. |
| The destination breaks with `shortas_cid` | Turn on **Exclude from conversion tracking** in the route's options. |

## Reference

Several conversions can share a page: add the script of each one.

### What an event can contain

| Option | Meaning |
|---|---|
| `value` | A number or decimal text with at most 4 decimals. Without it, the step's default value applies. |
| `currency` | A code such as `EUR`. Without it, the conversion's currency applies. |
| `external_id` | Your own number, such as an order number. |
| `event_id` | Marks a repeat of the same event. Created for you when you leave it out. |
| `test` | `true` shows the event under **Events** without counting it. Works before you activate the conversion. |

From your server, add the `step`, the `click_id` and, if you report later, `occurred_at`: a time such as `2026-12-27T10:15:00Z`, at most 90 days ago.

A refund needs a `refund_id` of your own, the `external_id` of the event it belongs to, the `value`, and the same currency. The same `refund_id` counts once.

### Answers to your server

| Status | Meaning |
|---|---|
| 202 | The event is stored. The answer contains its `event_id`. |
| 400 | The field named in the answer isn't valid. |
| 401 | The secret key is missing or wrong. |
| 403 | The site isn't among the allowed origins. |
| 408, 413 | The request was too slow, or larger than 16 KB. |
| 409 | The conversion isn't active. |
| 429, 503 | Try again after the number of seconds in `Retry-After`. |

When you try again, send the same `event_id`, `external_id` or `refund_id`, because the first request may have been stored after all.

### Consent and cookies

Until the visitor agrees, up to 20 events wait in the page. `shortas.consent(false)` deletes the cookies and drops those events. The cookie is called `_shortas_` followed by your public key, and lasts as long as the attribution window.
