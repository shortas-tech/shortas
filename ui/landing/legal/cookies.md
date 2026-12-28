---
title: Cookie policy
label: Cookies
version: draft
published: false
---
This page lists everything Shortas stores in browsers: cookies, and entries in the browser's own storage, which work in a similar way. Responsible is {{company.name}}, {{company.address}}.

## Our website, guide and dashboard

We only store what is needed for the service or for a setting you chose. That needs no consent, so we don't show a cookie banner. We use no cookies for advertising or for measuring visits.

The website and the customer guide set no cookies. The guide remembers whether you chose light or dark colours, as `starlight-theme` in local storage until you clear it, and which parts of its menu are open, as `sl-sidebar-state` in session storage until the tab is closed.

Our sign-in page, and the dashboard after you sign in, store:

| Name | Kind | What for | How long |
|---|---|---|---|
| Cookies of the sign-in page | cookie | to keep you signed in and protect the form | until you sign out, or up to a few days |
| `oidc.…` | session storage | your sign-in in this tab | until the tab is closed |
| `auth.ssoChecked` | session storage | whether an existing sign-in was looked for | until the tab is closed |
| `shortas.upgradeIntent` | session storage | the plan you chose on our website | until used, or the tab is closed |
| `shortas.currentWorkspaceId` | local storage | the workspace you used last | until you clear it |
| `shortas.routesLayout` | local storage | whether links are shown as a list or a grid | until you clear it |
| `theme` | local storage | light or dark colours | until you clear it |

## Short links

Opening a short link does not set a cookie.

## Websites that use our conversion tracking

Customers can add our script to their own website to see which links lead to sales. On that website, and not on ours, it sets this cookie:

| Name | What for | How long |
|---|---|---|
| `_shortas_` followed by the customer's key | remembers the click ID of the short link you came from, so that a purchase or sign-up can be counted for that link | as long as the customer counts conversions after a click: 1 to 90 days |

The cookie contains only the click ID.

**For customers:** this cookie is usually not strictly necessary, so in many countries you must ask your visitors first. Whether and how to do that is up to you. Add `data-consent="required"` to the script, and it stores and sends nothing until you call `shortas.consent(true)`.

## Deleting

You can delete cookies and stored data in your browser's settings at any time. You are then signed out and your settings are reset.

Questions? Write to {{company.privacyEmail}}. More about your data is in the [privacy policy](/privacy/).
