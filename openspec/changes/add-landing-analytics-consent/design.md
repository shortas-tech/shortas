# Design

## Context

See proposal.md for the reasons.

- The landing page is a React app that reads settings from `window.__APP_ENV__`, written by `entrypoint.sh` or Terraform. After `add-legal-pages-and-terms` the site also has static policy pages without scripts.
- The landing page, `app.`, `api.`, `docs.` and, in dev, short links share a parent domain. By default Google Analytics sets its cookies on that parent domain.
- CloudFront serves the bare domain and `www.` alike. The Hetzner setups only serve the bare domain.
- No site sends a Content-Security-Policy today.

## Goals / Non-Goals

**Goals:**

- Without consent, the page behaves as if Google Analytics did not exist.
- One small module decides about consent, so another purpose could be added later.

**Non-Goals:**

- Categories to choose from. There is one optional purpose.
- Data about visitors who reject.

## Decisions

### 1. The script is added only after "Accept"

`gtag.js` is not in `index.html`. The consent module adds the script when the choice is "accepted", at once or on later visits. This is what Google calls [basic consent mode](https://developers.google.com/tag-platform/security/concepts/consent-mode).

*Alternative:* advanced consent mode, which loads the script first and sends pings without cookies. Rejected: Google then receives the IP address before consent.

### 2. Our own banner

One purpose needs two buttons and a stored value. The banner is a region at the bottom of the screen, not a dialog: it doesn't trap the focus or block the page. In the document it comes before the main content, so keyboard and screen reader users meet it early. Closing it without a choice is not offered on a first visit. When it was opened from the footer, it can be closed and the choice stays.

*Alternative:* a consent management platform. Rejected: another third party on the page, a monthly cost, and more than one purpose needs. To be looked at again if advertising is added.

### 3. The choice in `localStorage`

`shortas.consent` holds `{ version, analytics, at }`. It is valid for 6 months and for the current `version`, a constant that is raised when purposes or recipients change. Anything unreadable counts as no choice. If storage fails, the choice lives in memory.

Storing the choice needs no consent itself. A cookie would be sent to the server, which has no use for it.

There is no record on our side of who agreed. Keeping one would mean identifying visitors who have no account. The version, texts and code in Git show what was asked.

### 4. Settings for Google Analytics

| Setting | Value | Why |
|---|---|---|
| `cookie_domain` | `none` | the cookie stays on this host |
| `cookie_expires` | what is left of the choice's 6 months, in seconds | a cookie set on a later visit doesn't outlast the choice |
| `cookie_update` | `false` | visits don't extend it |
| `allow_google_signals` | `false` | no advertising features |
| `allow_ad_personalization_signals` | `false` | same |
| consent for `ad_storage`, `ad_user_data`, `ad_personalization` | `denied` | same |
| consent for `analytics_storage` | `granted`, and `denied` on withdrawal | cookies aren't set again after they were deleted |

The names were checked against Google's documentation in December 2026. It now prefers `gtag('set')` or Tag Manager for settings, but says that `config` keeps working; `config` is used because it needs no further tool. In the Google Analytics property, set the shortest data retention that is useful, and turn off Google signals and links to Google Ads.

### 5. Withdrawing

Rejecting after an acceptance sets `window['ga-disable-<ID>'] = true`, deletes `_ga` and `_ga_*` on the host, and stores the choice. The script can't be unloaded, but with the flag it sends nothing. Accepting again in the same visit clears the flag.

### 6. Events

`track(name, params)` does nothing without consent, so components don't have to check. Events are `start_free` with the place on the page, and `select_plan` with the plan key. The calls to action are plain links that leave the page; `gtag` sends with `sendBeacon`, so no click is delayed.

"Enhanced measurement" in the property can record outbound clicks as well. It is turned off, so that clicks aren't counted twice.

### 7. "Cookie settings" by address

The footer button and the address `/#cookie-settings` open the banner. The policy pages have no script, so the cookie policy simply links to that address.

### 8. Redirect `www.` in the CloudFront function

`pages.js` redirects a host that starts with `www.` to the same address without it, keeping the query. The guide uses the same function but has no such host, so nothing changes there.

*Alternative:* a separate distribution for `www.`. Rejected: more to run for one redirect.

### 9. The setting

`REACT_APP_GA_MEASUREMENT_ID` in `env.js`, empty by default. The example files show the template `G-XXXXXXXXXX`. It has the form of a real ID, so the code names it and treats it as empty. So does any value that isn't `G-` followed by capital letters and digits, because it becomes part of a script address. Terraform accepts an ID only together with `policies_published`, because the banner links to the cookie policy. Tests and local trials use a made-up ID, `G-TEST000000`, with Google's answers replaced. In Terraform it is a variable of the environment.

## Risks / Trade-offs

- **[Many visitors reject, so figures are too low]** → Expected. Compare sources with each other, and take the number of sign-ups from the database.
- **[Campaigns can't be linked to finished sign-ups]** → Accepted with "landing page only". Adding the dashboard later needs shared consent across subdomains.
- **[Google changes cookies or settings]** → A browser check of the requests and cookies is part of the tasks, and is repeated when the setup changes.
- **[A supervisory authority objects to transfers to the US]** → The privacy policy names them. Emptying the measurement ID turns everything off.
- **[A Content-Security-Policy is added later]** → It has to allow Google's addresses for the landing page only.

## Migration Plan

1. Finish and publish the policies of `add-legal-pages-and-terms`.
2. Release the landing page without a measurement ID: nothing changes for visitors.
3. Create the property. Check requests and cookies once with its real ID in `dev`.
4. Publish the updated policies, then set the measurement ID in `prod`.

To go back, empty the measurement ID.
