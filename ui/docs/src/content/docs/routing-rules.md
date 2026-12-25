---
title: Routing rules
description: Send visitors of one link to different pages by country, language, device or chance.
---

One link can lead to several pages. Each **condition** has its own destination and says who goes there. Everyone else goes to the link's own destination.

## How the destination is chosen

![An example with two conditions. A click arrives. Condition 1: is the country Germany? If yes, the visitor goes to example.com/de. If no, condition 2: is the system iOS? If yes, the visitor goes to example.com/app. If no condition matched, the visitor goes to the link's own destination, example.com. The first condition that matches decides.](../../assets/routing-order.svg)

Conditions are checked from top to bottom, and the first that matches decides. Put the most specific one first.

## Add a condition

1. Edit the route and open **Conditional Routes**.
2. Choose **Add condition** and enter its **Destination URL**.
3. Choose **Add rule**, then what to look at, how to compare, and the value.
4. Add more conditions if you need them, and move them into the right order.
5. Save.

![Two conditions of a link: the first leads to a page for iPhone, the second to a page for Android when the operating system equals Android.](../../assets/screens/conditions.png)

## What you can use

| Rule | What it looks at |
|---|---|
| Country | The country of the visitor's network. |
| Language | The first language set in the visitor's browser. |
| Operating System | Windows, macOS, Linux, iOS, Android or ChromeOS. |
| User Agent (Browser) | Chrome, Firefox, Safari, Edge, Opera or Chromium, on phones, tablets and computers. |
| Device Type | Desktop, Mobile or Tablet. With **starts with** you can enter a model, such as `iPhone`. |
| Day of Week, Day of Month, Month, Date | The moment of the click. Days change at midnight UTC. |
| Random (A/B) | Chance. **less than** `50` sends half of the visitors to this destination, **less than** `20` a fifth. |

A condition can have several rules. It matches only when **all** of them match: with Country Germany and Operating System iOS, a visitor from Germany on Android isn't sent there.

**greater than**, **less than**, **after** and **before** don't include the value itself. For days of the week, count from Sunday, which is 0, to Saturday, which is 6.

### Split visitors between pages

For two equal halves, add one condition with Random **less than** `50`. The other half goes to the link's own destination.

With more pages, each condition only sees the visitors the ones above it left over. For three equal parts, use **less than** `33` in the first condition and **less than** `50` in the second.

## Compare the results

The statistics of a link with conditions have a **Variants** section. It lists each destination with its clicks and share, and its conversions if you [track them](/conversion-tracking/).

## If something doesn't work

| What you see | What to do |
|---|---|
| Everyone gets the link's own destination | Every rule of a condition has to match, so try it with one rule first. A visitor's country comes from their network, so a VPN changes it. |
| Everyone gets the first condition | It matches too much. Move the more specific one above it. |
| You always see the same page yourself | Your browser may remember a permanent redirect. Use code 302, and try a private window. |
