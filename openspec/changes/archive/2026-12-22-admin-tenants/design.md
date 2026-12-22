# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- Admin reads across tenants live in `admin_query.rs` behind `AdminRepository`, apart from the tenant repositories. Lists use a `(created_at, id)` cursor.
- `route_domains` holds the DNS status, reason and last check. `next_verification_check` exists but is never written: the API's message type leaves the field out, although the verification service sends it.
- The router's certificates are in its own store. The API can read one domain's expiry through `CertificateLookup`. The API's own `certificates` table is not what the router uses.
- The verification status doesn't stop the router: a domain with a failed check can still redirect while its A record points here.
- Shared domains belong to a system owner id that is no user, and are stored as `Verified` without checks.

## Goals / Non-Goals

**Goals:**
- Opening a page never depends on another service being up.
- Lists cost about the same however many routes a domain or workspace has beyond the page shown.

**Non-Goals:**
- A single "working / not working" verdict. The API can't know it, because it doesn't see what visitors get.
- Certificate state in the list, or as a filter.

## Decisions

**1. One DNS status with four values: `verified`, `failed`, `pending`, `shared`.** The admin API derives `shared` from `is_shared`, so the panel can't show a shared domain as verified by accident and the filter is one choice. Alternative: return the stored status plus a flag, which every reader would have to combine.

**2. Certificate and DNS settings are part of `GET admin/domains/{id}`.** They are read at the same time, each limited to 2 seconds (the clients' own limit is 5). The certificate is `{ "state": "valid" | "expired" | "none" | "unknown", "expiresAt" }`; the DNS records are absent when they can't be read. Failures are logged. Alternative: separate requests from the panel, which adds endpoints and loading states to save at most 2 seconds in a rare case.

**3. The list has no certificate column.** It would need a request per row. A bulk endpoint in the router's API is possible later.

**4. `none` is worded as "No certificate in the router".** Something in front of the router may serve HTTPS for the service's own domains, so the page doesn't claim more than it knows. The browser warning is mentioned for custom domains only.

**5. The next check time is an optional field of the message.** An older verification service, or a status without the time, still updates the domain. A missing time clears the stored one, so the page doesn't show a time from an earlier check. A time more than 5 minutes past is shown as overdue; the service looks for due domains every minute, so shorter delays are normal.

**6. Members and pending invitations have their own paged endpoints.** A workspace can have an unlimited number of members. `admin/workspaces/{id}` holds the rest. Pending means `status = 'Pending' AND expires_at > NOW()`, because expired invitations are marked only later. The query names its columns and leaves out `token_hash`.

**7. Count after choosing the page.** The lists select and limit the domains or workspaces first and count routes and members only for those rows. Workspace ids in `route_properties` are text of any case, so the count uses `LOWER(workspace_id)`, which has an index.

**8. The owner's block is shown as a fact about the owner.** A user's block stops the routes in workspaces they own. A domain's routes can be in someone else's workspace, so the page doesn't say that all its links are stopped; its routes list shows each status.

**9. The words for DNS reasons are copied into the panel.** The panel and dashboard are separate apps without shared code. An unknown reason is shown as it is, and `dns_error: <text>` as a DNS error with its text.

## Risks / Trade-offs

- [The two copies of the reason texts drift apart] → A panel test covers every reason the verification service has today, and unknown ones stay readable.
- [Domains checked before the deployment have no next check time] → Shown as unknown; filled at their next check, within about 30 minutes.
- [Emails of members and invited people become visible in the panel] → Administrators only, as for the users list. Not logged.
- [Search by part of a name reads the whole table] → Measured with 10,000 users, 20,000 workspaces, 10,000 domains and 500,000 routes (100,000 of them in one workspace): a page of domains takes 15 to 50 ms and of workspaces 250 to 360 ms, a search or filter at most 80 ms.
- [The dashboard's domain response starts to carry a next check time] → The field already exists there and is optional.

## Migration Plan

1. Deploy the API. It accepts messages with and without the next check time, and existing panel pages are unaffected.
2. Deploy the admin panel.

To roll back, restore the panel first, then the API. No data needs to be changed.
