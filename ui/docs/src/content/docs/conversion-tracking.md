---
title: Conversion tracking
description: See which links bring in sign-ups, orders and revenue.
---

:::note[Pro]
Conversion tracking is part of the Pro plan. In a workspace, the plan of its Owner counts.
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
shortas.track("YOUR-PUBLIC-KEY", "purchase", { value: 49.90, currency: "EUR", externalId: "order-1042" });
```

8. Choose **Send test event**. It appears under **Events**, marked as a test, and isn't counted.
9. Choose **Activate**. From then on, the links add `shortas_cid` to their destination's address.

`externalId` is your own number for the event. Reporting the same one twice counts once.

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
| After the attribution window | The conversion came later than the days you set. |
| Route is not covered | The conversion covers only chosen routes. Add this one. |
| The destination breaks with `shortas_cid` | Turn on **Exclude from conversion tracking** in the route's options. |
