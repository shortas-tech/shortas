# Proposal

## Why

The dashboard and the guide ask customers to point their domain at our IP address with an A record. If that address ever changes, because the Hetzner location is lost or we move to AWS, every customer has to change their DNS. This is cheap to avoid before the first customer and nearly impossible afterwards.

## What Changes

- Each environment has a **target name** that we control, for example `links.shortas.com`, whose A records are the addresses of the short-link load balancer.
- The dashboard's DNS instructions and the guide cover three cases:
  1. **Subdomain** (`go.example.com`): a CNAME to the target name. This is recommended.
  2. **Root domain** (`example.com`), where the DNS standard doesn't allow a CNAME, at a provider with a replacement for it (ALIAS, ANAME or CNAME flattening): that record, to the same name. The provider then follows a change of our address by itself.
  3. **Root domain at any other provider:** an A record with our address, as today.
- The guide says why the first two are better, and no longer says that a CNAME doesn't do. Which providers offer a replacement is checked before any is named. A provider's proxy, such as Cloudflare's, must stay off.
- Verification keeps checking the addresses a domain resolves to. The lookup follows CNAME records already, so this needs a test rather than new behaviour.
- Domains with an A record stay valid.
- **Clearer reasons:** a domain that doesn't point to us is no longer reported as "A record not found", which would confuse someone who created a CNAME.

Not included: asking existing domains to switch, and a list of the domains that don't use a CNAME. A script can look them up when our address is about to change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-domain-verification`: the DNS configuration includes the target name, the dashboard shows it, and a domain that reaches an allowed address through a CNAME passes the A check.
- `admin-panel`: a domain's page lists the target name too.

## Impact

- **`workers/domain-verifier`, `api`**: a setting for the target name, returned with the DNS configuration.
- **`ui/dashboard`**: the DNS instructions of a domain.
- **`ui/admin`**: a domain's records and the reasons.
- **`infra/hetzner`, `infra/hetzner-budget`**: the setting and its documentation.
- **`ui/docs`**: `domains.md` and its drawing and screenshot. The `customer-guide` spec stays as it is.
- **DNS**: the target name must exist, with a short lifetime, before the first customer adds a domain.
- **Limit**: customers in the third case still have to change it if our address changes.
