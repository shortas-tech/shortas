# Proposal

## Why

The dashboard shows a domain as "Verified" as soon as its DNS records are right. Its certificate comes a minute or two later, and until then browsers warn about the connection. The owner is told that all is well and sees a warning, and if the certificate can't be issued at all, nobody tells them.

## What Changes

- Cert Bot reports each domain's certificate on RabbitMQ: that one was issued and until when it is valid, or that issuing failed.
- The Management API stores what is reported with the domain and returns it with the domain, for verified domains. It asks no other service for it.
- The Domains page shows a verified domain without a valid certificate as "Issuing certificate", "No certificate" or "Certificate expired", with what the owner can do. It updates by itself while a certificate is being issued.
- The guide explains these three.

Not included:

- **The admin panel.** A domain's page there keeps showing what the router has, as its spec says.
- **When Cert Bot tries again.** It stores a time for the next attempt after an error but never reads it. That is a bug of its own.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-domain-tls`: the state of a domain's certificate is reported, stored with the domain and shown to its owner.

## Impact

- **`workers/cert-bot`**: publishes to RabbitMQ, which it only reads from today.
- **`api`**: another consumer, two columns on `route_domains`, and a new optional field `certificate` in the domain responses. The public API with keys doesn't change.
- **`ui/dashboard`**: the Domains page.
- **RabbitMQ**: a new exchange `certificate.state.changed` and a queue for the Management API. The services create both themselves.
- **Documentation**: the guide's page on domains, the architecture page and its drawing, and the Management API page.
