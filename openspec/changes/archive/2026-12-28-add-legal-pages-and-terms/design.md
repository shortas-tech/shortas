# Design

## Context

See proposal.md for the reasons.

- The landing page is a React app with one page and no router. Both nginx and the CloudFront function `app.js` answer every address with `index.html`.
- The Terraform `site` module also has the kind `pages`, used by the guide: one file per address, and a real 404. `publish-site.sh` tells the two kinds apart by the files in the image, checking for an app first.
- Sign-in pages are Cognito's on AWS and Keycloak's elsewhere. Cognito has no setting for texts (`sign-in-style.tf`).
- `JwtAuth` already refuses blocked users for the whole API and the MCP server, except for `GET /api/v1/user/me`. The dashboard reacts with `ACCOUNT_SUSPENDED_EVENT` and reads its profile before anything else.
- The `users` table holds only users whose email is known.
- The guide already serves its fonts itself, with `@fontsource-variable`.

Facts the policies have to reflect:

| Data | Where | Kept |
|---|---|---|
| Clicks with full IP address, location, device, browser | ClickHouse `click_stream` | 13 months |
| Totals per link, with unique counts derived from IP addresses | ClickHouse aggregates | no limit |
| Account: email, name | Cognito or Keycloak, Postgres | until deleted by hand |
| Payments | Polar | Polar's own terms |
| Dashboard: session, theme, workspace, list layout, chosen plan | browser storage | session, or until cleared |
| `_shortas_<key>` on customers' sites | cookie | attribution window |

## Goals / Non-Goals

**Goals:**

- One way to ask for acceptance on both identity providers.
- The code can be released before the texts are ready, and does nothing until they are.

**Non-Goals:**

- An editor for policies. Texts change through Git, like the rest of the site.
- Emailing users about new versions. That can be done by hand while there are few.

## Decisions

### 1. Ask in the dashboard, enforce in the API

The dashboard shows the screen, and the API refuses everything else. This covers new users, invited members, API clients and AI assistants with one rule.

*Alternative:* a checkbox on the sign-up form. Rejected: Cognito can't show it without replacing its hosted pages, it can't ask again, and it misses existing users.

*Alternative:* only a dashboard screen. Rejected: someone who signs up while connecting an AI assistant may never see the dashboard.

### 2. The check sits beside the one for blocked users

`JwtAuth` checks suspension first, then the Terms. Exempt are:

- `GET /api/v1/user/me`, which gains `terms: { version, required, previously_accepted }`
- `POST /api/v1/user/terms-acceptance`
- `/api/v1/admin/*`, the only paths the admin panel calls. They check the administrator role themselves.

Paths are compared exactly, or by whole segments for the prefix, so `/api/v1/administrator` is not exempt.

`GET /user/me` carries the state, so the dashboard needs no extra request at start.

An accepted version is cached per user without expiry, because a record never goes away. "Not accepted" is never cached, so acceptance counts at once on every instance. The cache is limited in size, like that of blocked users. If the lookup fails, the request is allowed and a warning is logged: a failing lookup must not lock everyone out.

### 3. A table of its own

`terms_acceptances (user_id, version, accepted_at)` with the primary key `(user_id, version)`. Inserts use `ON CONFLICT DO NOTHING`, which keeps the first record. There is no foreign key to `users`: that row is missing for users without an email, and the record should outlive it.

The IP address and browser are not stored. The signed-in user and the time are enough, and more would be one more thing to protect.

*Alternative:* a column on `users`. Rejected: it loses the history.

### 4. The version is a date in the API's settings

`[terms] version` (`APP__TERMS__VERSION`) names the current version, for example `2027-01-15`. Empty is the default and turns everything off. Anything else but a date stops the API at startup. Error messages give the dashboard's address, which the API already knows from `[email] dashboard_base_url`.

The Markdown file has the same version in its front matter. Corrections change the text and an "updated" date but not the version, so nobody is asked again.

The request to accept carries the version the user saw. If it isn't the current one, the API answers 409.

*Alternative:* the API reads the version from the landing site. Rejected: the API would depend on a website being up.

### 5. Policies are Markdown, built into static pages

Texts live in `ui/landing/legal/*.md`, so a lawyer's changes are easy to apply and compare. A small Vite plugin turns them into `build/<name>/index.html` with a shared template and stylesheet, using `marked` as a development dependency. There is no script on these pages.

Front matter: `title`, `version`, `updated`, `published`. Replaced Terms move to `legal/terms/<version>.md` and are built to `/terms/<version>/`.

The company's details are in one file, `legal/company.json`, and the texts refer to them as `{{company.name}}` and so on. Until there is a legal entity it holds a template: the name "Shortas Ltd", `[TODO: ...]` for number, address, country and privacy contact, and `"template": true`. Registering a company, under whatever name, then changes one file. The texts must not assume a country's law: governing law and supervisory authority are fields too.

Only pages with `published: true` are built. The build fails if one of them contains `[TODO` or if the company is still a template. The name alone looks real, so it needs that mark: a page must not present an unregistered company as "Ltd". The development server also shows drafts, with a notice, and so does the landing page of the local Docker stack and of a test server that sets `LEGAL_DRAFTS=true`. The image has a second build for this, outside the folder that is served and released to AWS. The footer uses the same list, as `GUIDE_PAGES` does for the guide.

*Alternative:* pages in React with a router. Rejected: they would need JavaScript, and add a router to a site with one page.

*Alternative:* put them in the guide. Rejected: legal pages belong to the main address, and the guide has its own navigation.

### 6. The landing site becomes a site of pages

Terraform's `landing` gets `kind = "pages"`, which gives real 404s and `/terms` → `/terms/`. The `pages` kind also has to cache `/static/*` and the icons as `app` does. nginx answers unknown addresses with `404.html`.

`publish-site.sh` treats an image with a `404.html` as pages and finds the folder with hashed files: `static` or `_astro`. The landing build brings its own `asset-manifest.json`, which must be kept rather than written anew.

### 7. The dashboard learns the landing address

A new runtime setting `REACT_APP_LANDING_URL`, set in Terraform and the Compose files. The guide gets the same one and uses its existing `data-env-link`. Without it, the links are left out.

The footer links depend only on this setting. It is therefore set in an environment when the policies are published there.

### 8. The acceptance screen comes before the router

`App.tsx` shows it where it shows `AccountSuspended`: after the profile is read, before setup, invitations and workspaces. The address stays the same, so an invitation or a chosen plan continues afterwards. A `TERMS_NOT_ACCEPTED` answer raises an event that brings the screen back in open tabs.

Unsaved input in an open tab is lost when that happens. New versions are rare, so this is accepted.

### 9. Fonts from packages

The landing page, dashboard and admin panel use `@fontsource-variable/*`, as the guide does. Vite puts the files in `static/`, which is already cached for good. The packages have all the scripts of the typeface, and browsers load only those a page needs.

Keycloak themes can't use packages, so the needed `woff2` files and their licences are copied into each theme's `resources/fonts`.

## Risks / Trade-offs

- **[The texts are wrong or incomplete]** → A lawyer reviews them before `published: true`. The table above is the source for facts.
- **[The entity is not a "Ltd", or is in another country]** → Name, governing law and authority are fields. The lawyer's review happens after the entity is known.
- **[The API asks for a version the site doesn't show]** → The release order below, and a check in the deployment guide that compares both.
- **[Every signed-in user is stopped by a new version]** → Intended, but only for material changes. Links keep working.
- **[Changing the landing site's kind breaks its releases]** → `publish-site.sh` is tested against images of the landing page, the dashboard and the guide.
- **[API clients fail with a new error]** → The code and message say what to do, and the API documentation describes it.

## Migration Plan

1. Release the script and Terraform changes, then the landing page, API and dashboard. The version is empty, so nothing is enforced.
2. Once the company is registered, fill in `legal/company.json`, remove `template`, and have the texts reviewed. Set `published: true` and release the landing page.
3. Set `REACT_APP_LANDING_URL` for the dashboard and the guide.
4. Set `APP__TERMS__VERSION`. From now on users are asked.

To go back, empty `APP__TERMS__VERSION`. Records stay.
