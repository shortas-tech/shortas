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

![Create two records where you manage your domain's DNS. A TXT record named _shortas-domain-challenge.go.example.com, with a value that starts with shortas-verify=, proves the domain is yours. An A record for go.example.com, with the address shown in the dashboard, sends visitors to Shortas. Shortas checks both, marks the domain as verified, and a certificate for https is issued.](../../assets/domain-records.svg)

This is how the dashboard shows them:

![The DNS records for links.example.com in the dashboard: a TXT record for ownership and an A record that points the domain to the servers, each with a copy button.](../../assets/screens/domain-records.png)

Once the domain is **Verified**, you can choose it for new links. The certificate for `https` is issued and renewed for you. Leave the records in place: Shortas keeps checking them.

## If verification fails

The status under the domain names the first problem found. Fix it and choose **Verify** again.

| Status | What to do |
|---|---|
| TXT record not found | Create the TXT record. Many providers add your domain to the name by themselves: then enter only `_shortas-domain-challenge.go`. |
| TXT record value incorrect | Copy the value again, whole and without spaces. |
| A record not found | Create the A record. A CNAME to another service doesn't do. |
| A record points to wrong IP | Use an address shown in the dashboard. If your provider has a proxy in front of the domain, turn it off for this name. |
| AAAA record points to wrong IP | Remove the AAAA record, or use an address from the dashboard if it lists one. |
| DNS lookup timed out | Your DNS provider didn't answer. Try again later. |

## Your own start and error pages

**Custom pages** on a domain sets where visitors go when they open the domain without a link (**Custom Index Page**), or a link that doesn't exist (**Custom 404 Page**).

## Remove a domain

Deleting a domain affects every link on it, and conversions that use it stop receiving events. The dashboard names them before you confirm.

How many domains you can add depends on your plan. See [Plans and limits](/plans/).
