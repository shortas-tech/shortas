# Design

## Context

Domain Verifier owns the DNS settings and returns them at `/v1/dns-config`. The Management API passes them to the dashboard, and to the admin panel as part of a domain. A domain passes when it resolves to an allowed address. The resolver follows CNAME records, and the code already skips them in the answers.

## Goals / Non-Goals

**Goals:**
- New customers point at a name we control, so that we can change our address without them.
- An installation without a target name works as today.

**Non-Goals:**
- Requiring a CNAME, or asking existing domains to switch.
- Detecting how a domain points at us (see "No list of domains without a CNAME").
- Terraform for AWS, which is paused. The setting works there too and is documented.

## Decisions

**One optional setting in Domain Verifier: `dns.target_name` (`APP__DNS__TARGET_NAME`).** Like the addresses, the name has one source, so the dashboard can't show something that the check doesn't know about. It is optional because a small installation may have no such name. On Hetzner the variable is `DOMAIN_TARGET_NAME`. The deploy script warns when it is empty, because it can't be added usefully once customers have pointed at an address.

**The check stays based on addresses.** Requiring the CNAME itself would refuse A records and root domains, where providers replace the name by its addresses. The allowed addresses must therefore include all those of the target name. When our address changes, the new one is added to the allowed list first, then the target name is changed, then the old one is removed.

**Both cases are shown, instead of guessing whether a name is a root domain.** `example.co.uk` is a root domain and `go.example.com` isn't; telling them apart needs a list of public suffixes that changes over time. The table recommends the CNAME, and the part for root domains is below it.

**The reasons `a_record_missing` and `a_record_invalid` keep their names but get other words** in the dashboard, admin panel and guide: "Domain doesn't point to our servers yet" and "Domain points to another address". "A record not found" would confuse someone who was told to create a CNAME.

**The guide names four providers for root domains,** checked in their own documentation on 2026-12-29: [Cloudflare](https://developers.cloudflare.com/dns/cname-flattening/set-up-cname-flattening/) (CNAME, flattened on every plan), [Namecheap](https://www.namecheap.com/support/knowledgebase/article.aspx/10128/2237/how-to-create-an-alias-record), [Porkbun](https://kb.porkbun.com/article/85-how-to-connect-your-root-domain-when-your-web-host-wont-provide-an-ip-address) and [DNSimple](https://support.dnsimple.com/articles/alias-record/) (ALIAS). [Amazon Route 53](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/resource-record-sets-choosing-alias-non-alias.html) has an ALIAS record that only leads to AWS resources, so it needs the A record. The guide says so, because the name suggests otherwise.

**No list of domains without a CNAME.** The proposal made it optional. DNS can't tell a root domain with an A record from one with a provider's replacement, and a script can look up all domains when the list is needed. Nothing has to be stored now for that.

## Risks / Trade-offs

- **The target name becomes permanent.** Once a customer uses it, it must exist for as long as they do. → Choose it before the first customer, under a domain we will keep.
- **A CAA record at the target name also applies to every domain that points there,** because certificate authorities follow the CNAME. → The deployment docs say to have none there, or to allow Let's Encrypt.
- **IPv6:** if the target name has an AAAA record that isn't in the allowed list, and the list isn't empty, every domain that uses the name fails. → Documented with the setting.
- **During an update** the Management API can talk to an older Domain Verifier. → A missing target name counts as none.
