---
title: Links
description: Create short links, give them a QR code, and choose how they look when shared.
---

A short link sends its visitors to a destination you choose and can change at any time. The dashboard calls a link and its settings a **route**.

## Create a link

1. Open **Routes** and choose **New route**.
2. Choose the **Workspace** and the **Domain**. Only verified domains are listed.
3. Enter the **Short Link**, the part after the domain, or choose **Generate** for a random one.
4. Enter the **Destination URL** in full, including `https://`.
5. Choose **Create Route**.

![The form for a new route, with the workspace, domain, short link, the resulting short address and the destination URL filled in.](../../assets/screens/new-link.png)

The domain and short link can't be changed later. The destination can, and you can [move the link to another workspace](/workspaces/#move-a-link-to-another-workspace).

## Permanent or temporary

**Redirect Options** sets the HTTP code of the redirect. The default, 302, is right for most links.

| Code | Meaning |
|---|---|
| 302 | Temporary. Browsers ask again on every visit, so every click counts and a new destination works at once. |
| 307 | Like 302, and keeps the request method. |
| 301, 308 | Permanent. Browsers remember the destination, so later visits may skip Shortas: they aren't counted, and don't notice a new destination. |

## Add a QR code

1. In **Routes**, open the menu of the link and choose **QR Code**.
2. Choose the style, the colours and the size, and add a logo with **Choose image** if you like.
3. Choose **Save** to keep the design, or **Download SVG** to use it. An SVG stays sharp at any size.

![The QR code page, with the dots style, colours, size and logo on the left and the code on the right.](../../assets/screens/qr-code.png)

The code holds the short address, so you can change the link's destination after printing. Keep strong contrast between **Foreground** and **Background**, and try the code with a phone before you print it.

## Choose the preview

Chat and social apps show a title and picture for a link. To set your own:

1. Edit the route and open **Tags & Options**.
2. Turn on **Enable OpenGraph**.
3. Enter a **Preview title** of at most 200 characters. The description and the image are optional.
4. Save.

![The preview fields under Enable OpenGraph: title, description and image URL.](../../assets/screens/preview.png)

People who open the link still go to the destination, and the apps that fetch the preview aren't counted as clicks.

## If something doesn't work

| What you see | What to do |
|---|---|
| The link you want is already taken | Each short link exists once per domain. Choose another. |
| Your domain isn't in the list | It isn't verified yet. See [Your own domain](/domains/). |
| **New route** is locked | The plan of the workspace's Owner allows no more links. See [Plans and limits](/plans/). |
| An app shows the old preview | Apps keep previews for a while. It changes when the app asks again. |
| The preview image is refused | It needs a full `https` address. |
| The link shows a page saying it is blocked | See [Blocked links](/blocked-links/). |
