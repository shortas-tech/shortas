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

| Rule | How to set it |
|---|---|
| Country | **equals** or **is one of**. |
| Language | **equals** or **is one of**. The language set in the visitor's browser. |
| Operating System | **equals** Windows, Linux, iOS or Android. For Apple computers use **starts with** `Mac`. |
| User Agent (Browser) | **starts with** `Chrome`, `Firefox`, `Edge` or `Opera`, which includes phones. For Safari, use **ends with** `Safari`. |
| Device Type | **starts with** `iPhone` or `iPad`. |
| Day of Week, Day of Month | **equals** or **is one of**. Days change at midnight UTC. |
| Random (A/B) | **greater than** `50` sends about half of the visitors to this destination. |

:::caution[Known limits]
Use one rule per condition: with several, a visitor who matches any of them is sent to the destination. Month and Date rules, and comparisons with **greater than** or **less than** other than the one above, don't work as their names suggest yet.
:::

## Compare the results

The statistics of a link with conditions have a **Variants** section. It lists each destination with its clicks and share, and its conversions if you [track them](/conversion-tracking/).

## If something doesn't work

| What you see | What to do |
|---|---|
| Everyone gets the link's own destination | Check the comparison and value against the table. A visitor's country comes from their network, so a VPN changes it. |
| Everyone gets the first condition | It matches too much. Move the more specific one above it. |
| You always see the same page yourself | Your browser may remember a permanent redirect. Use code 302, and try a private window. |
