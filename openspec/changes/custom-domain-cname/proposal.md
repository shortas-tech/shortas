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
- **Optional:** administrators can list the domains that don't use a CNAME, to know whom to email before our address changes. DNS doesn't show whether a root domain uses an A record or a provider's replacement, so the list holds both and says so.

Not included: asking existing domains to switch.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-domain-verification`: the DNS configuration includes the target name, the dashboard shows it, and a domain that reaches an allowed address through a CNAME passes the A check.

## Impact

- **`workers/domain-verifier`, `api`**: a setting for the target name, returned with the DNS configuration.
- **`ui/dashboard`**: the DNS instructions of a domain.
- **For the optional list**: Domain Verifier records whether a check went through a CNAME, and the admin panel or a script shows the list. The `admin-panel` spec changes if it is the panel.
- **`ui/docs`**: `domains.md` and its drawing and screenshot. Check the `customer-guide` spec when writing the specs.
- **DNS**: the target name must exist, with a short lifetime, before the first customer adds a domain.
- **Limit**: customers in the third case still have to change it if our address changes.
