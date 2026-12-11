# Design

## Context

The redirect service parses each click's User-Agent with `uaparser` and stores only the parsed fields in `click_stream`: `os_family`, `os_version`, `user_agent_family`, `user_agent_version`, `device_brand`, `device_family`, `device_model` and `is_bot`. The raw User-Agent string is not stored. `device_family` is a model name ("iPhone", "Mac", "Galaxy S23", "Other", "Spider"). Nothing records a device type.

The dashboard gets that data from two places, and they carry different fields:

```
 Clickstream page                         Dashboard Devices chart
 GET /clickstream (per click)             GET /stats/devices (aggregated)
 +-------------------------------+        +------------------------------+
 | osFamily, osVersion           |        | device_family, os_family     |
 | userAgentFamily, ...Version   |        | total_clicks, unique_clicks  |
 | deviceFamily, deviceModel     |        |  (no browser, no bot flag,   |
 | isBot                         |        |   top 100 rows)              |
 +-------------------------------+        +------------------------------+
```

The Clickstream filters on the client, over the clicks it has already fetched. The dashboard uses `lucide-react` icons, which include generic device icons but no browser or OS brand marks.

## Goals / Non-Goals

**Goals:**
- One classification function, used by both the Clickstream and the Devices chart, so "device type" means the same thing everywhere in the dashboard.
- Icons that follow the current theme (light and dark) like the existing lucide icons.

**Non-Goals:**
- Changing what the redirect service records, or classifying in the backend.
- Brand-accurate, full-colour logos.

## Decisions

### Classify in the dashboard, not the backend
Both views already receive every field the rule needs. A backend `device_type` column would need a ClickHouse migration, changes to the materialized views and a backfill, all to get the same result. The MCP `top_devices` field would benefit from a backend classification, but it is out of scope (see proposal). If it is ever wanted, the rule below can move to the aggregator as it stands.

### The classification rule
Rules are checked in this order, and the first match wins:

```
 1. isBot                                         -> bot
 2. device_family == "Spider"                     -> bot
 3. device_family == "iPad"                       -> tablet
 4. os == Android:
      browser is Chrome, Chromium, Firefox,
        Edge or Opera (no "Mobile" variant)       -> tablet
      otherwise                                   -> mobile
 5. os in iOS, Windows Phone, KaiOS, BlackBerry   -> mobile
 6. os in Windows, Mac OS X, Linux, Ubuntu,
          Fedora, Chrome OS, FreeBSD              -> desktop
 7. otherwise ("Other", "_unknown", empty)        -> unknown
```

Rule 4 uses the fact that Android tablets leave `Mobile` out of the User-Agent, so uaparser reports `Chrome` rather than `Chrome Mobile`. Only browsers that have a separate mobile name in uaparser (Chrome, Chromium, Firefox, Edge, Opera) carry that signal. Samsung Internet and in-app browsers (Instagram, Facebook) have the same name on phones and tablets, so they count as mobile. Real clicks confirmed this: a Galaxy S23 running Samsung Internet is reported as `Samsung Internet` on `Android`. The Devices chart has no browser field, so for the chart, Android always falls to "mobile". Phones are the large majority of Android traffic, so that error is small. Name comparisons ignore case.

The function takes a plain `{ os, browser?, device?, isBot? }` object, so each view maps its own field names into it. The chart sums the rows of each device type, as `utils/clickStats.ts` already does for browsers, then keeps the slices in order of clicks.

Alternative considered: matching on `device_brand` or `device_model` lists to find tablets. Rejected: those lists never end, and the browser signal covers the common case.

### Curated inline SVG icons, monochrome
A small module maps family names to icon components:

- Browsers: Chrome (Chrome, Chrome Mobile, Chrome Mobile iOS, Chromium), Safari (Safari, Mobile Safari), Firefox (Firefox, Firefox Mobile, Firefox iOS), Edge (Edge, Edge Mobile), Opera (Opera, Opera Mobile), Samsung Internet. Anything else gets the generic browser icon (lucide `Globe`).
- Operating systems: Apple (Mac OS X, iOS, iPadOS), Windows, Android, Linux (Linux, Ubuntu, Fedora), Chrome OS. Anything else gets lucide `Monitor`.
- Device types: lucide `Monitor` (desktop), `Smartphone` (mobile), `Tablet` (tablet), `Bot` (bot), `HelpCircle` (unknown).

Icons are simplified single-path marks drawn with `fill="currentColor"` at the size of the existing table icons (14px), and are `aria-hidden` because the name is always printed next to them.

Alternatives considered:
- `simple-icons` package: CC0 and complete for most brands, but Microsoft had Windows and Edge removed. Those are two of our most common values, so we would need our own marks anyway, on top of a large dependency.
- Icon CDN or icon font: loads from a third-party origin on every dashboard view, which the spec forbids.
- Full-colour logos: look out of place next to the monochrome lucide icons, and some read badly in dark mode.

### Keep the model name, as a second line
Users who relied on the old Device text ("iPhone", "Galaxy S23") keep it under the type label. Values that carry no information ("Other", "_unknown", empty, "Spider") are hidden.

## Risks / Trade-offs

- [iPads running iPadOS 13 or later send a desktop Safari User-Agent] → They count as desktop. Every UA-based analytics tool has this limit, and it is noted in the proposal's out-of-scope list.
- [Android in-app browsers (webviews) are not always reported as "Mobile"] → Some phone clicks may count as tablet. Accepted. The unit tests pin the rule down so it can be tuned later.
- [The Devices chart only sees the top 100 model/OS rows] → A long tail of rare models drops out of the totals. The effect on the slice shares is negligible, and it matches the chart's current behaviour.
- [Brand marks are trademarks] → Each mark is used only to name that product next to its own name. This is the same practice as other analytics dashboards.

## Migration Plan

Frontend-only and stateless: deploy the dashboard. Rolling back means deploying the previous dashboard build.
