---
title: Your own domain
description: Connect a domain, create its DNS records, and see when it is ready or what is wrong.
---

Links on your own domain, such as `go.example.com/spring`, show your name instead of ours. You need a domain you control and access to its DNS settings, usually where you bought it.

:::note[Use a subdomain]
Use a name that isn't in use yet, such as `go.example.com`. All visitors of that name go to Shortas, so don't use the address of your website.
:::

## Connect a domain

1. Open **Domains**, choose **Add Domain**, and enter the name without `https://`.
2. The dashboard lists the DNS records to create. Copy them from there: the values are yours alone.
3. Create the records where you manage the domain's DNS.
4. Choose **Verify**. New records can take minutes, sometimes hours, to be visible everywhere. Shortas also checks by itself every 5 minutes.

![Create two records where you manage your domain's DNS. A TXT record named _shortas-domain-challenge.go.example.com, with a value that starts with shortas-verify=, proves the domain is yours. A CNAME record for go.example.com, with the name shown in the dashboard, sends visitors to Shortas. Shortas checks both, marks the domain as verified, and a certificate for https is issued.](../../assets/domain-records.svg)

This is how the dashboard shows them:

![The DNS records for links.example.com in the dashboard: a TXT record for ownership and a CNAME record that points the domain to the servers, each with a copy button. Below them is what to do for a root domain.](../../assets/screens/domain-records.png)

Once the domain is **Verified**, you can choose it for new links. The certificate for `https` is issued and renewed for you. That usually takes a minute or two after the check. While the domain shows **Issuing certificate**, browsers still warn visitors. Leave the records in place: Shortas keeps checking them.

## Which record points the domain to us

| Your domain | Record to create |
|---|---|
| A subdomain, such as `go.example.com` | **CNAME** with the name shown in the dashboard |
| A root domain, such as `example.com` | **ALIAS**, **ANAME** or a flattened **CNAME** with the same name, if your provider has one of them |
| A root domain at any other provider | **A** with the address shown in the dashboard |

The first two follow us by themselves if our address ever changes. With an A record you would have to change it yourself, or your links would stop working. An A record also works for a subdomain, but a CNAME is safer.

DNS doesn't allow a normal CNAME for a root domain, so providers have a replacement for it:

- **Cloudflare:** create a CNAME with the name `@`. It is flattened automatically on every plan.
- **Namecheap, Porkbun, DNSimple:** create an ALIAS record.
- **Amazon Route 53:** its alias records only lead to Amazon's own services. Use an A record.

:::caution[Keep your provider's proxy off]
If your provider can put a proxy in front of the name, turn it off for this record. At Cloudflare, choose **DNS only**. Otherwise the check finds the proxy's address instead of ours.
:::

A name can't have a CNAME record along with others. Remove any A or AAAA record of the same name first. The TXT record has a name of its own and stays.

## If verification fails

The status under the domain names the first problem found. Fix it and choose **Verify** again.

| Status | What to do |
|---|---|
| TXT record not found | Create the TXT record. Many providers add your domain to the name by themselves: then enter only `_shortas-domain-challenge.go`. |
| TXT record value incorrect | Copy the value again, whole and without spaces. |
| Domain doesn't point to our servers yet | Create the [CNAME, ALIAS or A record](#which-record-points-the-domain-to-us). If you have, check its name and value for typing errors. |
| Domain points to another address | Remove other A and AAAA records of this name, and use the value shown in the dashboard. If your provider has a proxy in front of the domain, turn it off for this name. |
| AAAA record points to wrong IP | Remove the AAAA record, or use an address from the dashboard if it lists one. |
| DNS lookup timed out | Your DNS provider didn't answer. Try again later. |

## If there is no certificate

A verified domain can still lack a valid certificate. Browsers then warn your visitors. The dashboard shows it next to **Verified**:

| Label | What to do |
|---|---|
| Issuing certificate | Wait a minute or two. The page updates by itself. |
| No certificate | We couldn't get one and keep trying. If your domain has a CAA record, it must allow `letsencrypt.org`. Without a CAA record there is nothing to change. |
| Certificate expired | We couldn't renew it and keep trying. Check the CAA record as above. |

A CAA record of the domain above counts too: one at `example.com` also applies to `go.example.com`.

## Your own start and error pages

**Custom pages** on a domain sets where visitors go when they open the domain without a link (**Custom Index Page**), or a link that doesn't exist (**Custom 404 Page**).

## Remove a domain

Deleting a domain affects every link on it, and conversions that use it stop receiving events. The dashboard names them before you confirm.

How many domains you can add depends on your plan. See [Plans and limits](/plans/).
