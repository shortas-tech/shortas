# custom-domain-verification Specification

## Purpose

Lets a user prove they control a custom domain and confirms that the domain points at the service, before the domain is used for short links and certificates.

## Requirements

### Requirement: Domain name normalization
The system SHALL normalize a domain name when the domain is created: lowercase it and remove one trailing dot. The normalized name SHALL be stored and used for the challenge value and all DNS lookups.

#### Scenario: Mixed case and trailing dot
- **WHEN** a user adds `Go.Example.com.`
- **THEN** the domain is stored as `go.example.com`

### Requirement: TXT challenge value
When a domain is created, the system SHALL set its challenge value to `shortas-verify=` followed by the first 32 lowercase hex characters of HMAC-SHA256, keyed with the server's TXT secret, over `<normalized name>:<owner email>`. The value SHALL be stored on the domain. The owner email SHALL NOT be stored.

#### Scenario: Same name and owner email
- **WHEN** a domain is deleted and the same owner email adds the same name again, with the same TXT secret
- **THEN** the new domain gets the same challenge value as before

#### Scenario: Same owner email after a fresh deployment
- **WHEN** the system is redeployed with empty databases and the same TXT secret, and a user with the same email adds the same name
- **THEN** the domain gets the same challenge value as before, even if the user's account ID is different

#### Scenario: Different owner email
- **WHEN** two users with different emails add the same name, at different times
- **THEN** their domains get different challenge values

#### Scenario: Email not in the value
- **WHEN** someone reads a domain's published TXT record
- **THEN** the record does not contain the owner's email, and the email cannot be derived from it without the TXT secret

### Requirement: Challenge value is fixed after creation
The system SHALL NOT recompute a domain's stored challenge value after creation, including when the owner's email or the TXT secret changes.

#### Scenario: Owner changes email
- **WHEN** the owner of a verified domain changes their email
- **THEN** the domain's challenge value is unchanged and the domain stays verified on its next check

### Requirement: Owner email required to add a domain
The system SHALL reject adding a domain when the authenticated user has no email, without creating the domain.

#### Scenario: Token without email
- **WHEN** a user whose token carries no email adds a domain
- **THEN** the request fails with a validation error and no domain is created

### Requirement: Challenge record shown to the owner
The domain response SHALL include the stored challenge value. The DNS configuration response SHALL include the TXT record name prefix. The dashboard SHALL show the record name `<prefix>.<domain name>` and the stored challenge value, and copy exactly those.

#### Scenario: Owner views DNS instructions
- **WHEN** the owner opens DNS instructions for a domain
- **THEN** the dashboard shows a TXT record named `_shortas-domain-challenge.<domain name>` with the domain's stored challenge value, and not the domain ID

### Requirement: TXT ownership check
A domain SHALL pass the TXT check when any TXT record at `<prefix>.<domain name>` equals its stored challenge value after trimming surrounding whitespace. Strings within one TXT record SHALL be joined before comparing.

#### Scenario: Matching record
- **WHEN** the TXT record at `_shortas-domain-challenge.go.example.com` equals the domain's challenge value
- **THEN** the TXT check passes

#### Scenario: One of several records matches
- **WHEN** several TXT records exist at the challenge name and one equals the challenge value
- **THEN** the TXT check passes

#### Scenario: No matching record
- **WHEN** TXT records exist at the challenge name but none equals the challenge value
- **THEN** verification fails with reason `txt_record_mismatch`

#### Scenario: No record
- **WHEN** no TXT record exists at the challenge name
- **THEN** verification fails with reason `txt_record_missing`

#### Scenario: Domain ID as the value
- **WHEN** the TXT record contains the domain's ID instead of its challenge value
- **THEN** verification fails with reason `txt_record_mismatch`

### Requirement: A record check
A domain SHALL pass the A check when at least one of the IPv4 addresses it resolves to is in the configured allowed IPv4 list, whether they come from its own A records or from the name that a CNAME record leads to. Other addresses SHALL NOT cause a failure.

#### Scenario: One allowed address among others
- **WHEN** a domain resolves to one allowed IPv4 address and one other address
- **THEN** the A check passes

#### Scenario: Allowed address through a CNAME
- **WHEN** `go.example.com` has a CNAME record to the target name, whose A record is an allowed address
- **THEN** the A check passes

#### Scenario: CNAME to another service
- **WHEN** a domain has a CNAME record to a name whose addresses are all outside the allowed list
- **THEN** verification fails with reason `a_record_invalid`

#### Scenario: No A records
- **WHEN** a domain has no A records
- **THEN** verification fails with reason `a_record_missing`

#### Scenario: Only other addresses
- **WHEN** none of a domain's A records is in the allowed list
- **THEN** verification fails with reason `a_record_invalid`

### Requirement: AAAA record check
When the allowed IPv6 list is empty, the system SHALL skip the AAAA check. Otherwise a domain with no AAAA records SHALL pass. A domain with AAAA records SHALL pass when at least one is in the allowed list.

#### Scenario: IPv6 not configured
- **WHEN** the allowed IPv6 list is empty
- **THEN** the AAAA check passes without a lookup

#### Scenario: No AAAA records
- **WHEN** the allowed IPv6 list is not empty and a domain has no AAAA records
- **THEN** the AAAA check passes

#### Scenario: Only other IPv6 addresses
- **WHEN** a domain has AAAA records and none is in the allowed IPv6 list
- **THEN** verification fails with reason `aaaa_record_invalid`

### Requirement: Check order and result
Verification SHALL run the TXT, A and AAAA checks in that order and stop at the first failure. A domain that passes all three SHALL be marked verified.

#### Scenario: TXT fails
- **WHEN** the TXT check fails
- **THEN** the domain is marked failed with the TXT reason and the A and AAAA checks are not run

#### Scenario: All pass
- **WHEN** the TXT, A and AAAA checks all pass
- **THEN** the domain is marked verified

### Requirement: DNS errors fail the check
A DNS timeout during any check SHALL fail verification with reason `dns_timeout`. Any other resolver error SHALL fail it with reason `dns_error` and the error message. A missing AAAA record is not an error.

#### Scenario: Timeout
- **WHEN** a DNS lookup for the domain times out
- **THEN** verification fails with reason `dns_timeout`

### Requirement: Shared domains come only from administrator configuration
Shared domains SHALL be created automatically from the shared domains setting that administrators maintain. A user's request to add or update a domain SHALL NOT make it shared, and SHALL NOT change whether an existing domain is shared.

#### Scenario: Configured name is created at startup
- **WHEN** the service starts with `links.example.net` in the shared domains setting and no domain of that name exists
- **THEN** a shared domain `links.example.net` is created, not owned by any user, and offered to every user

#### Scenario: User asks for a shared domain
- **WHEN** a user adds `bank.example` with a request that asks for it to be shared
- **THEN** the request is refused with 400 naming the field, and no domain is created

#### Scenario: User tries to share an existing domain
- **WHEN** a user updates their own domain with a request that asks for it to be shared
- **THEN** the request is refused with 400 naming the field, and the domain stays unshared

### Requirement: Shared domains skip DNS checks
Shared domains SHALL be marked verified with reason `shared_domain` without any DNS lookups and without a challenge value. No other domain SHALL skip the checks, including by name.

#### Scenario: Configured shared domain
- **WHEN** `shortas.space` and `links.example.net` are configured as shared domains and are checked
- **THEN** both are marked verified with reason `shared_domain`, no DNS queries are made, and the verified status is published

#### Scenario: Shared domain removed from the setting
- **WHEN** `shortas.space` is no longer configured as shared and a user owns a domain with that name
- **THEN** that domain goes through the TXT, A and AAAA checks like any other

#### Scenario: Shared domain has no challenge record
- **WHEN** a shared domain is returned to a user
- **THEN** it has no challenge value and the dashboard shows no TXT instructions for it

### Requirement: Removing a domain stops its verification
When a user removes a domain, the system SHALL stop checking it and SHALL stop publishing its status. This SHALL happen even if the verification service is unavailable at the time of removal, once it is available again.

#### Scenario: Domain removed
- **WHEN** a user removes a domain
- **THEN** the domain is no longer checked and no further status is published for it

#### Scenario: Verification service down during removal
- **WHEN** a user removes a domain while the verification service is unavailable
- **THEN** the domain is removed from verification once the service is available again

### Requirement: Re-adding a domain verifies it again
When a domain is registered for verification and the verification service still holds a domain with the same name and owner, that record SHALL be replaced by the new registration's identity, challenge value and shared flag, and checked again. Registering the same domain again SHALL update its challenge value and shared flag without losing its status.

#### Scenario: Re-added without changing DNS
- **WHEN** a user removes a verified domain and adds it again with the same account email, and its TXT and A records are unchanged
- **THEN** the new domain is verified without any DNS change

#### Scenario: Leftover record from an earlier removal
- **WHEN** the verification service still holds a record for a removed domain, and the same owner adds that name again
- **THEN** the new domain is registered, checked and verified as if no leftover existed

#### Scenario: Existing shared domain after upgrade
- **WHEN** the verification service holds a shared domain registered before the shared flag existed, and the domain is registered again at startup
- **THEN** it gains the shared flag and is verified with reason `shared_domain` without DNS checks

### Requirement: Shared domain names are reserved
Users SHALL NOT be able to add a domain whose normalized name matches an existing domain, including a shared one.

#### Scenario: User adds a shared name in another form
- **WHEN** `shortas.space` is shared and a user adds `Shortas.Space.`
- **THEN** the request fails as a duplicate and no domain is created

### Requirement: Rechecking
The system SHALL recheck verified domains at the configured verified interval, and failed or pending domains at the configured failed interval. After each check it SHALL publish the domain's status and reason.

#### Scenario: Verified domain later breaks
- **WHEN** a verified domain's TXT record is removed and the domain is next due for a check
- **THEN** the domain is marked failed with reason `txt_record_missing` and the new status is published

#### Scenario: Owner fixes DNS
- **WHEN** a failed domain's records are corrected
- **THEN** it is marked verified no later than one failed interval after DNS propagates

### Requirement: Next check time is recorded
When a domain's status is published after a check, the time of its next scheduled check SHALL be stored with the domain and returned wherever the domain's last check time is. A status without that time SHALL still be applied, and SHALL clear the stored time.

#### Scenario: Failed domain
- **WHEN** a check of `go.example.com` fails and the next check is scheduled 5 minutes later
- **THEN** the domain is stored as failed with that next check time

#### Scenario: Status without a next check
- **WHEN** a published status carries no next check time
- **THEN** the status and reason are stored and the domain has no next check time

### Requirement: DNS instructions open while needed
On the Domains page, a domain's DNS instructions SHALL start open while the domain is not verified and closed once it is. The user SHALL be able to open and close them either way.

#### Scenario: Pending domain
- **WHEN** the owner opens Domains and `links.northwind.example` is pending
- **THEN** its DNS records are shown under its row, each with a control that copies its value

#### Scenario: Verified domain
- **WHEN** the owner opens Domains and `go.northwind.example` is verified
- **THEN** its DNS records are hidden until the owner opens them

### Requirement: Target name for custom domains
An operator SHALL be able to set a target name: a name whose addresses are those of the service, for custom domains to point at. The DNS configuration response SHALL include it, without surrounding spaces and without a trailing dot. When none is set, the response SHALL carry no target name.

#### Scenario: Target name set
- **WHEN** the target name is set to `links.example.net.` and the DNS configuration is read
- **THEN** it includes the target name `links.example.net` along with the allowed addresses

#### Scenario: No target name
- **WHEN** the target name is empty or not set
- **THEN** the service starts, and the DNS configuration has the allowed addresses and no target name

### Requirement: Owner is shown how to point the domain
When there is a target name, the dashboard's DNS instructions SHALL recommend a CNAME record from the domain to the target name. When there is none, they SHALL show the A record, and the AAAA record if IPv6 is configured, as the records to create. Each value SHALL have a control that copies it.

#### Scenario: Subdomain
- **WHEN** the target name is `links.example.net` and the owner opens the DNS instructions of `go.example.com`
- **THEN** the dashboard shows a CNAME record from `go.example.com` to `links.example.net`, and copies exactly `links.example.net`

#### Scenario: No target name
- **WHEN** there is no target name and the owner opens the DNS instructions
- **THEN** the dashboard shows the A record with the allowed addresses and mentions no CNAME

### Requirement: Owner is shown how to point a root domain
When there is a target name, the dashboard's DNS instructions SHALL also say what to do for a root domain, which can't have a CNAME record: use the provider's ALIAS, ANAME or flattened CNAME record with the same target name, and only if the provider has none, an A record with an allowed address.

#### Scenario: Root domain
- **WHEN** the target name is `links.example.net` and the owner opens the DNS instructions of `example.com`
- **THEN** the dashboard says to use ALIAS, ANAME or a flattened CNAME with `links.example.net`, and gives the addresses for an A record in case the provider has none of them
