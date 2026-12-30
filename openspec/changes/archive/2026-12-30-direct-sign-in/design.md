# Design

## Context

See proposal.md for the reason. Facts that shape the approach:

- `initAuth` in `ui/dashboard/src/config/auth.ts` asks Keycloak quietly (`prompt=none`) for a session, once per browser tab. Without one, the app shows `/logged-out`. On Cognito it doesn't ask at all.
- Visitors with an upgrade intent (`/?upgrade=pro`) already go straight to sign-in.
- Signed-in users are kept per tab, in `sessionStorage`. Other tabs learn of a session only from the provider.
- The landing page and the dashboard have different addresses, so the landing page can't see whether a visitor has a session.
- Both providers offer the register form directly. Keycloak 26.8 lists `create` among its supported prompts, and on the local stack `prompt=create` opened the form, with a link back to sign-in. Cognito documents `/signup` on its sign-in domain with the same parameters as `/oauth2/authorize`, and `prompt=none` for managed login, which the AWS setup uses. Cognito hasn't been tried yet.

## Goals / Non-Goals

**Goals:** one way to start a session for both providers, without the check once per tab.

**Non-Goals:**
- Showing on the landing page whether a visitor is signed in
- Changing the admin panel, which already goes straight to sign-in

## Decisions

### What each address does without a session

| Address | What happens |
|---|---|
| `/logged-out` | The page is shown, and the provider isn't asked |
| `/invite/<token>` | Asks quietly for a session as today, then shows the invitation either way |
| `/signup` | Asks quietly for a session. If there is none, opens the register form |
| `/callback` | Finishes the attempt, see below |
| anything else | Opens sign-in, which returns to that address |

For ordinary pages no quiet check is needed: with a session, the provider answers a normal sign-in request at once. That is also why a session from another tab is found.

`/signup` needs the check, because the register form would otherwise appear for people who are signed in. `login_required` leads to the register form. `interaction_required` means that the provider knows the user but needs something from them, so it leads to sign-in.

*Alternative:* `/?signup` like `/?upgrade=`. A path is easier to read and to share, and needs no storage.

### Opening the register form
On Keycloak, the normal request with `prompt=create`. On Cognito, the same request sent to `/signup` on the sign-in domain instead of the authorization endpoint. Both return to `/callback` like a sign-in, so the API and the providers' settings don't change.

### Coming back from the provider
The state of the request holds the address to return to, and for a quiet check what to do if there is no session. Only addresses of the dashboard itself are accepted, as today. `/signup` and `/logged-out` are never returned to: those users go to `/dashboard`.

Any error other than the answers to a quiet check shows the existing "Sign-in is unavailable" page, and so does an attempt the browser no longer knows, for example from a bookmarked form. "Try again" starts a new sign-in. This is what prevents an endless loop between dashboard and provider.

### A session that ends while the dashboard is open
Requests to the API renew the tokens first. When the provider refuses with `invalid_grant`, the session has ended and the signed-out page appears. Until now such requests only failed, because the page appeared only after a 401 and an expired token was never sent. When the provider can't be reached, nothing changes: the current token is used while it is valid.

### Back button
Automatic redirects replace the entry in the browser's history (`redirectMethod: 'replace'`). Otherwise going back from the form would open the dashboard, which would lead to the form again. Redirects after a click keep their entry.

### Landing page
"Log in" is a plain link before "Start free", and moves into the mobile menu at the width where the menu appears. It leads to the dashboard's address, and "Start free" and "Get started" to `/signup` there. "Log in" isn't counted as `start_free`, which stays the figure for new visitors.

Pro, Agency and "Connect an assistant" keep their addresses. They open the sign-in form, which links to the register form, because existing customers use them too.

## Risks / Trade-offs

- [Cognito's `/signup` behaves differently than documented] → Tests cover the address that is built. It is tried by hand when the AWS environment runs again, which is not planned now. If it fails, `/signup` can open the sign-in form there.
- [Registration is turned off in a Keycloak realm] → `/signup` would end on an error of Keycloak. Every realm of this project allows registration, and `realm-export.json` sets it.
- [The landing page is released before the dashboard] → `/signup` shows the old signed-out page, as "Start free" does today. Release the dashboard first.
- [Someone opens the dashboard by accident and sees a form] → Accepted. The form belongs to Shortas and going back works.
