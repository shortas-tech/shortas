use anyhow::Result;
use async_trait::async_trait;
use hickory_resolver::{
    config::{ResolverConfig, GOOGLE},
    net::{runtime::TokioRuntimeProvider, DnsError, NetError},
    proto::rr::RData,
    TokioResolver,
};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, info, warn};

use crate::model::{Domain, VerificationReason, VerificationStatus};
use crate::settings::DnsSettings;

/// Why a DNS lookup returned no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupError {
    /// The name exists but has no records of the requested type, or does not exist.
    NoRecords,
    Timeout,
    Other(String),
}

/// The DNS queries verification needs.
#[async_trait]
pub trait DnsLookup: Send + Sync {
    /// TXT records at `name`, each with its strings joined.
    async fn txt(&self, name: &str) -> Result<Vec<String>, LookupError>;
    async fn ipv4(&self, name: &str) -> Result<Vec<Ipv4Addr>, LookupError>;
    async fn ipv6(&self, name: &str) -> Result<Vec<Ipv6Addr>, LookupError>;
}

/// [`DnsLookup`] backed by Google's public DNS servers.
pub struct HickoryLookup {
    resolver: TokioResolver,
}

impl HickoryLookup {
    pub fn new() -> Result<Self> {
        Self::with_servers(ResolverConfig::udp_and_tcp(&GOOGLE))
    }

    fn with_servers(servers: ResolverConfig) -> Result<Self> {
        let mut builder = TokioResolver::builder_with_config(
            servers,
            TokioRuntimeProvider::default(),
        );
        let opts = builder.options_mut();
        opts.timeout = Duration::from_secs(5);
        opts.attempts = 2;
        Ok(Self {
            resolver: builder.build()?,
        })
    }
}

fn lookup_error(e: NetError) -> LookupError {
    match e {
        // A refusal or failure answered by the domain's servers counts as no records.
        NetError::Dns(DnsError::NoRecordsFound(_) | DnsError::ResponseCode(_)) => LookupError::NoRecords,
        NetError::Timeout => LookupError::Timeout,
        _ => LookupError::Other(e.to_string()),
    }
}

// The answers may also hold the CNAME records that led to the ones asked for.
#[async_trait]
impl DnsLookup for HickoryLookup {
    async fn txt(&self, name: &str) -> Result<Vec<String>, LookupError> {
        let response = self.resolver.txt_lookup(name).await.map_err(lookup_error)?;
        Ok(response
            .answers()
            .iter()
            .filter_map(|record| match &record.data {
                RData::TXT(txt) => Some(txt.txt_data.iter().map(|bytes| String::from_utf8_lossy(bytes)).collect()),
                _ => None,
            })
            .collect())
    }

    async fn ipv4(&self, name: &str) -> Result<Vec<Ipv4Addr>, LookupError> {
        let response = self.resolver.ipv4_lookup(name).await.map_err(lookup_error)?;
        Ok(response
            .answers()
            .iter()
            .filter_map(|record| match &record.data {
                RData::A(a) => Some(a.0),
                _ => None,
            })
            .collect())
    }

    async fn ipv6(&self, name: &str) -> Result<Vec<Ipv6Addr>, LookupError> {
        let response = self.resolver.ipv6_lookup(name).await.map_err(lookup_error)?;
        Ok(response
            .answers()
            .iter()
            .filter_map(|record| match &record.data {
                RData::AAAA(aaaa) => Some(aaaa.0),
                _ => None,
            })
            .collect())
    }
}

#[derive(Clone)]
pub struct DnsVerifier {
    lookup: Arc<dyn DnsLookup>,
    txt_record_name: String,
    allowed_ipv4: Vec<Ipv4Addr>,
    allowed_ipv6: Vec<Ipv6Addr>,
}

#[derive(Debug, Clone)]
pub struct VerificationResult {
    pub status: VerificationStatus,
    pub reason: VerificationReason,
}

impl VerificationResult {
    fn failed(reason: VerificationReason) -> Self {
        Self {
            status: VerificationStatus::Failed,
            reason,
        }
    }
}

impl DnsVerifier {
    pub fn new(settings: &DnsSettings) -> Result<Self> {
        Ok(Self::with_lookup(settings, Arc::new(HickoryLookup::new()?)))
    }

    /// Verifier using `lookup` for DNS queries.
    pub fn with_lookup(settings: &DnsSettings, lookup: Arc<dyn DnsLookup>) -> Self {
        let allowed_ipv4: Vec<Ipv4Addr> = settings
            .allowed_ipv4
            .iter()
            .filter_map(|s| s.parse().ok())
            .collect();

        let allowed_ipv6: Vec<Ipv6Addr> = settings
            .allowed_ipv6
            .iter()
            .filter_map(|s| s.parse().ok())
            .collect();

        info!(
            "DNS verifier initialized with {} allowed IPv4 and {} allowed IPv6 addresses",
            allowed_ipv4.len(),
            allowed_ipv6.len()
        );

        Self {
            lookup,
            txt_record_name: settings.txt_record_name.clone(),
            allowed_ipv4,
            allowed_ipv6,
        }
    }

    pub async fn verify(&self, domain: &Domain) -> VerificationResult {
        info!("Verifying domain: {} (id: {})", domain.name, domain.id);

        // Shared domains come only from the administrators' configuration
        // (the management API sets this flag); they need no DNS proof.
        if domain.skip_dns_checks {
            return VerificationResult {
                status: VerificationStatus::Verified,
                reason: VerificationReason::SharedDomain,
            };
        }

        // Step 1: Check TXT record
        if let Err(reason) = self
            .check_txt_record(&domain.name, domain.txt_challenge_value.as_deref())
            .await
        {
            return VerificationResult::failed(reason);
        }

        // Step 2: Check A records (required)
        if let Err(reason) = self.check_a_records(&domain.name).await {
            return VerificationResult::failed(reason);
        }

        // Step 3: Check AAAA records (optional - only fail if present and invalid)
        if let Err(reason) = self.check_aaaa_records(&domain.name).await {
            return VerificationResult::failed(reason);
        }

        VerificationResult {
            status: VerificationStatus::Verified,
            reason: VerificationReason::TxtRecordValid,
        }
    }

    async fn check_txt_record(
        &self,
        domain_name: &str,
        expected_value: Option<&str>,
    ) -> Result<(), VerificationReason> {
        // Domains registered before challenge values existed have none; they
        // must be re-added. Never fall back to the domain ID.
        let Some(expected_value) = expected_value else {
            warn!("No TXT challenge value stored for domain: {}", domain_name);
            return Err(VerificationReason::TxtRecordMismatch);
        };

        let txt_domain = format!("{}.{}", self.txt_record_name, domain_name);
        debug!("Checking TXT record: {}", txt_domain);

        match self.lookup.txt(&txt_domain).await {
            Ok(records) => {
                for txt_data in &records {
                    debug!("Found TXT record: {}", txt_data);
                    if txt_data.trim() == expected_value {
                        info!("TXT record valid for domain: {}", domain_name);
                        return Ok(());
                    }
                }
                if records.is_empty() {
                    warn!("TXT record missing for domain: {}", domain_name);
                    return Err(VerificationReason::TxtRecordMissing);
                }
                warn!(
                    "TXT record mismatch for domain {}: expected {}",
                    domain_name, expected_value
                );
                Err(VerificationReason::TxtRecordMismatch)
            }
            Err(LookupError::NoRecords) => {
                warn!("TXT record missing for domain: {}", domain_name);
                Err(VerificationReason::TxtRecordMissing)
            }
            Err(LookupError::Timeout) => {
                warn!("DNS timeout for TXT record: {}", domain_name);
                Err(VerificationReason::DnsTimeout)
            }
            Err(LookupError::Other(e)) => {
                warn!("DNS error for TXT record {}: {}", domain_name, e);
                Err(VerificationReason::DnsError(e))
            }
        }
    }

    async fn check_a_records(&self, domain_name: &str) -> Result<(), VerificationReason> {
        debug!("Checking A records for: {}", domain_name);

        match self.lookup.ipv4(domain_name).await {
            Ok(ips) => {
                let result = evaluate_records(&ips, &self.allowed_ipv4).map_err(|e| match e {
                    RecordCheck::Missing => VerificationReason::ARecordMissing,
                    RecordCheck::NoMatch => VerificationReason::ARecordInvalid,
                });
                match &result {
                    Ok(()) => info!("A records valid for domain: {} ({:?})", domain_name, ips),
                    Err(VerificationReason::ARecordMissing) => {
                        warn!("No A records found for domain: {}", domain_name)
                    }
                    Err(_) => warn!(
                        "Invalid A records for domain {}: none of {:?} in allowed list {:?}",
                        domain_name, ips, self.allowed_ipv4
                    ),
                }
                result
            }
            Err(LookupError::NoRecords) => {
                warn!("A record missing for domain: {}", domain_name);
                Err(VerificationReason::ARecordMissing)
            }
            Err(LookupError::Timeout) => {
                warn!("DNS timeout for A record: {}", domain_name);
                Err(VerificationReason::DnsTimeout)
            }
            Err(LookupError::Other(e)) => {
                warn!("DNS error for A record {}: {}", domain_name, e);
                Err(VerificationReason::DnsError(e))
            }
        }
    }

    async fn check_aaaa_records(&self, domain_name: &str) -> Result<(), VerificationReason> {
        // AAAA records are optional - only check if we have allowed IPv6 addresses configured
        if self.allowed_ipv6.is_empty() {
            debug!(
                "No IPv6 addresses configured, skipping AAAA check for: {}",
                domain_name
            );
            return Ok(());
        }

        debug!("Checking AAAA records for: {}", domain_name);

        match self.lookup.ipv6(domain_name).await {
            // AAAA is optional: no records is fine; if present, at
            // least one must be one of ours (same rule as A records).
            Ok(ips) => match evaluate_records(&ips, &self.allowed_ipv6) {
                Ok(()) => {
                    info!("AAAA records valid for domain: {} ({:?})", domain_name, ips);
                    Ok(())
                }
                Err(RecordCheck::Missing) => {
                    debug!("No AAAA records for domain (OK): {}", domain_name);
                    Ok(())
                }
                Err(RecordCheck::NoMatch) => {
                    warn!(
                        "Invalid AAAA records for domain {}: none of {:?} in allowed list {:?}",
                        domain_name, ips, self.allowed_ipv6
                    );
                    Err(VerificationReason::AaaaRecordInvalid)
                }
            },
            // No AAAA records is fine
            Err(LookupError::NoRecords) => {
                debug!("No AAAA records for domain (OK): {}", domain_name);
                Ok(())
            }
            Err(LookupError::Timeout) => {
                warn!("DNS timeout for AAAA record: {}", domain_name);
                Err(VerificationReason::DnsTimeout)
            }
            Err(LookupError::Other(e)) => {
                warn!("DNS error for AAAA record {}: {}", domain_name, e);
                Err(VerificationReason::DnsError(e))
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum RecordCheck {
    /// The name resolved to no records of this type.
    Missing,
    /// Records exist but none of them is one of our IPs.
    NoMatch,
}

/// A domain may point at any subset of our IPs (one node, several, or all of
/// them), and may even keep extra records of its own during a migration —
/// so it passes when **at least one** resolved address is in `allowed`.
fn evaluate_records<T: PartialEq>(resolved: &[T], allowed: &[T]) -> Result<(), RecordCheck> {
    if resolved.is_empty() {
        return Err(RecordCheck::Missing);
    }
    if resolved.iter().any(|ip| allowed.contains(ip)) {
        Ok(())
    } else {
        Err(RecordCheck::NoMatch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dns_settings(ipv4: Vec<&str>, ipv6: Vec<&str>) -> DnsSettings {
        DnsSettings {
            txt_record_name: "_shortas-domain-challenge".into(),
            allowed_ipv4: ipv4.into_iter().map(String::from).collect(),
            allowed_ipv6: ipv6.into_iter().map(String::from).collect(),
            target_name: None,
        }
    }

    #[test]
    fn test_dns_verifier_new_parses_valid_ipv4() {
        let settings = dns_settings(vec!["203.0.113.10", "1.2.3.4"], vec![]);
        let verifier = DnsVerifier::new(&settings).unwrap();

        assert_eq!(verifier.allowed_ipv4.len(), 2);
        assert_eq!(verifier.allowed_ipv4[0], Ipv4Addr::new(203, 0, 113, 10));
        assert_eq!(verifier.allowed_ipv4[1], Ipv4Addr::new(1, 2, 3, 4));
    }

    #[test]
    fn test_dns_verifier_new_skips_invalid_ipv4() {
        let settings = dns_settings(vec!["203.0.113.10", "not-an-ip", "1.2.3.4"], vec![]);
        let verifier = DnsVerifier::new(&settings).unwrap();

        assert_eq!(verifier.allowed_ipv4.len(), 2);
    }

    #[test]
    fn test_dns_verifier_new_parses_valid_ipv6() {
        let settings = dns_settings(vec![], vec!["::1", "2001:db8::1"]);
        let verifier = DnsVerifier::new(&settings).unwrap();

        assert_eq!(verifier.allowed_ipv6.len(), 2);
        assert_eq!(verifier.allowed_ipv6[0], Ipv6Addr::LOCALHOST);
    }

    #[test]
    fn test_dns_verifier_new_skips_invalid_ipv6() {
        let settings = dns_settings(vec![], vec!["::1", "not-ipv6"]);
        let verifier = DnsVerifier::new(&settings).unwrap();

        assert_eq!(verifier.allowed_ipv6.len(), 1);
    }

    #[test]
    fn test_dns_verifier_new_stores_txt_record_name() {
        let settings = dns_settings(vec![], vec![]);
        let verifier = DnsVerifier::new(&settings).unwrap();

        assert_eq!(verifier.txt_record_name, "_shortas-domain-challenge");
    }

    #[test]
    fn test_dns_verifier_new_empty_lists() {
        let settings = dns_settings(vec![], vec![]);
        let verifier = DnsVerifier::new(&settings).unwrap();

        assert!(verifier.allowed_ipv4.is_empty());
        assert!(verifier.allowed_ipv6.is_empty());
    }

    #[test]
    fn test_verification_result_fields() {
        let result = VerificationResult {
            status: VerificationStatus::Verified,
            reason: VerificationReason::TxtRecordValid,
        };

        assert_eq!(result.status, VerificationStatus::Verified);
        assert_eq!(result.reason, VerificationReason::TxtRecordValid);
    }

    #[test]
    fn test_verification_result_clone() {
        let result = VerificationResult {
            status: VerificationStatus::Failed,
            reason: VerificationReason::ARecordMissing,
        };

        let cloned = result.clone();
        assert_eq!(cloned.status, VerificationStatus::Failed);
        assert_eq!(cloned.reason, VerificationReason::ARecordMissing);
    }

    fn v4(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }

    #[test]
    fn test_evaluate_records_single_match() {
        let allowed = [v4("203.0.113.10"), v4("203.0.113.11")];
        assert_eq!(evaluate_records(&[v4("203.0.113.11")], &allowed), Ok(()));
    }

    #[test]
    fn test_evaluate_records_passes_when_at_least_one_matches() {
        let allowed = [v4("203.0.113.10"), v4("203.0.113.11")];
        let resolved = [v4("198.51.100.1"), v4("203.0.113.10")];
        assert_eq!(evaluate_records(&resolved, &allowed), Ok(()));
    }

    #[test]
    fn test_evaluate_records_all_of_ours() {
        let allowed = [v4("203.0.113.10"), v4("203.0.113.11")];
        assert_eq!(evaluate_records(&allowed, &allowed), Ok(()));
    }

    #[test]
    fn test_evaluate_records_none_match() {
        let allowed = [v4("203.0.113.10")];
        let resolved = [v4("198.51.100.1"), v4("198.51.100.2")];
        assert_eq!(evaluate_records(&resolved, &allowed), Err(RecordCheck::NoMatch));
    }

    #[test]
    fn test_evaluate_records_empty() {
        let allowed = [v4("203.0.113.10")];
        assert_eq!(evaluate_records(&[], &allowed), Err(RecordCheck::Missing));
    }

    #[tokio::test]
    async fn test_verify_nonexistent_domain_fails() {
        let settings = dns_settings(vec!["203.0.113.10"], vec![]);
        let verifier = DnsVerifier::new(&settings).unwrap();

        let domain = Domain {
            txt_challenge_value: Some("shortas-verify=0123456789abcdef0123456789abcdef".into()),
            ..Domain::new(
                "d1".into(),
                "this-domain-definitely-does-not-exist-xyz123.example".into(),
                "o1".into(),
            )
        };

        let result = verifier.verify(&domain).await;
        assert_eq!(result.status, VerificationStatus::Failed);
    }

    // ---- Verification against a fake resolver ----

    use std::collections::HashMap;
    use std::sync::Mutex;

    const VALUE: &str = "shortas-verify=0123456789abcdef0123456789abcdef";
    const NAME: &str = "go.example.com";
    const TXT_NAME: &str = "_shortas-domain-challenge.go.example.com";

    /// Answers configured per name; anything unset is `NoRecords`.
    #[derive(Default)]
    struct FakeLookup {
        txt: HashMap<String, Result<Vec<String>, LookupError>>,
        ipv4: HashMap<String, Result<Vec<Ipv4Addr>, LookupError>>,
        ipv6: HashMap<String, Result<Vec<Ipv6Addr>, LookupError>>,
        queries: Mutex<Vec<String>>,
    }

    impl FakeLookup {
        fn txt(mut self, records: &[&str]) -> Self {
            self.txt.insert(TXT_NAME.into(), Ok(records.iter().map(|r| r.to_string()).collect()));
            self
        }
        fn txt_err(mut self, e: LookupError) -> Self {
            self.txt.insert(TXT_NAME.into(), Err(e));
            self
        }
        fn a(mut self, ips: &[&str]) -> Self {
            self.ipv4.insert(NAME.into(), Ok(ips.iter().map(|ip| ip.parse().unwrap()).collect()));
            self
        }
        fn a_err(mut self, e: LookupError) -> Self {
            self.ipv4.insert(NAME.into(), Err(e));
            self
        }
        fn aaaa(mut self, ips: &[&str]) -> Self {
            self.ipv6.insert(NAME.into(), Ok(ips.iter().map(|ip| ip.parse().unwrap()).collect()));
            self
        }
    }

    #[async_trait]
    impl DnsLookup for FakeLookup {
        async fn txt(&self, name: &str) -> Result<Vec<String>, LookupError> {
            self.queries.lock().unwrap().push(format!("TXT {name}"));
            self.txt.get(name).cloned().unwrap_or(Err(LookupError::NoRecords))
        }
        async fn ipv4(&self, name: &str) -> Result<Vec<Ipv4Addr>, LookupError> {
            self.queries.lock().unwrap().push(format!("A {name}"));
            self.ipv4.get(name).cloned().unwrap_or(Err(LookupError::NoRecords))
        }
        async fn ipv6(&self, name: &str) -> Result<Vec<Ipv6Addr>, LookupError> {
            self.queries.lock().unwrap().push(format!("AAAA {name}"));
            self.ipv6.get(name).cloned().unwrap_or(Err(LookupError::NoRecords))
        }
    }

    /// Our addresses: IPv4 203.0.113.10, and IPv6 2001:db8::10 when `ipv6`.
    async fn verify_with(lookup: FakeLookup, domain: Domain, ipv6: bool) -> (VerificationResult, Vec<String>) {
        let lookup = Arc::new(lookup);
        let settings = dns_settings(vec!["203.0.113.10"], if ipv6 { vec!["2001:db8::10"] } else { vec![] });
        let verifier = DnsVerifier::with_lookup(&settings, lookup.clone());
        let result = verifier.verify(&domain).await;
        let queries = lookup.queries.lock().unwrap().clone();
        (result, queries)
    }

    fn user_domain() -> Domain {
        Domain {
            txt_challenge_value: Some(VALUE.into()),
            ..Domain::new("d1".into(), NAME.into(), "o1".into())
        }
    }

    fn passing() -> FakeLookup {
        FakeLookup::default().txt(&[VALUE]).a(&["203.0.113.10"])
    }

    fn assert_failed(result: &VerificationResult, reason: VerificationReason) {
        assert_eq!(result.status, VerificationStatus::Failed);
        assert_eq!(result.reason, reason);
    }

    // TXT check (stored challenge value)

    #[tokio::test]
    async fn txt_matching_stored_value_verifies() {
        let (result, _) = verify_with(passing(), user_domain(), false).await;
        assert_eq!(result.status, VerificationStatus::Verified);
        assert_eq!(result.reason, VerificationReason::TxtRecordValid);
    }

    #[tokio::test]
    async fn txt_with_surrounding_whitespace_matches() {
        let lookup = FakeLookup::default().txt(&[&format!("  {VALUE} ")]).a(&["203.0.113.10"]);
        let (result, _) = verify_with(lookup, user_domain(), false).await;
        assert_eq!(result.status, VerificationStatus::Verified);
    }

    #[tokio::test]
    async fn txt_one_match_among_several_records() {
        let lookup = FakeLookup::default()
            .txt(&["v=spf1 -all", VALUE, "google-site-verification=x"])
            .a(&["203.0.113.10"]);
        let (result, _) = verify_with(lookup, user_domain(), false).await;
        assert_eq!(result.status, VerificationStatus::Verified);
    }

    #[tokio::test]
    async fn txt_mismatch_fails() {
        let lookup = FakeLookup::default().txt(&["shortas-verify=ffffffffffffffffffffffffffffffff"]);
        let (result, _) = verify_with(lookup, user_domain(), false).await;
        assert_failed(&result, VerificationReason::TxtRecordMismatch);
    }

    #[tokio::test]
    async fn txt_missing_record_fails() {
        let (result, _) = verify_with(FakeLookup::default(), user_domain(), false).await;
        assert_failed(&result, VerificationReason::TxtRecordMissing);
    }

    #[tokio::test]
    async fn txt_domain_id_is_not_accepted() {
        let lookup = FakeLookup::default().txt(&["d1"]).a(&["203.0.113.10"]);
        let (result, _) = verify_with(lookup, user_domain(), false).await;
        assert_failed(&result, VerificationReason::TxtRecordMismatch);
    }

    #[tokio::test]
    async fn txt_without_stored_value_fails_even_if_record_holds_the_id() {
        let domain = Domain::new("d1".into(), NAME.into(), "o1".into());
        let lookup = FakeLookup::default().txt(&["d1"]).a(&["203.0.113.10"]);
        let (result, _) = verify_with(lookup, domain, false).await;
        assert_failed(&result, VerificationReason::TxtRecordMismatch);
    }

    #[tokio::test]
    async fn txt_timeout_and_error() {
        let (result, _) =
            verify_with(FakeLookup::default().txt_err(LookupError::Timeout), user_domain(), false).await;
        assert_failed(&result, VerificationReason::DnsTimeout);

        let (result, _) = verify_with(
            FakeLookup::default().txt_err(LookupError::Other("servfail".into())),
            user_domain(),
            false,
        )
        .await;
        assert_failed(&result, VerificationReason::DnsError("servfail".into()));
    }

    // Shared domains

    #[tokio::test]
    async fn shared_domain_verified_without_lookups() {
        for name in ["shortas.space", "links.example.net"] {
            let domain = Domain {
                skip_dns_checks: true,
                ..Domain::new("s1".into(), name.into(), "__system__".into())
            };
            let (result, queries) = verify_with(FakeLookup::default(), domain, true).await;
            assert_eq!(result.status, VerificationStatus::Verified);
            assert_eq!(result.reason, VerificationReason::SharedDomain);
            assert_eq!(result.reason.to_string(), "shared_domain");
            assert!(queries.is_empty(), "{queries:?}");
        }
    }

    #[tokio::test]
    async fn shortas_space_without_flag_is_checked_like_any_domain() {
        let domain = Domain::new("d1".into(), "shortas.space".into(), "o1".into());
        let (result, _) = verify_with(FakeLookup::default(), domain, false).await;
        assert_failed(&result, VerificationReason::TxtRecordMismatch);
    }

    // A records

    #[tokio::test]
    async fn a_one_allowed_among_others_passes() {
        let lookup = FakeLookup::default().txt(&[VALUE]).a(&["198.51.100.1", "203.0.113.10"]);
        let (result, _) = verify_with(lookup, user_domain(), false).await;
        assert_eq!(result.status, VerificationStatus::Verified);
    }

    #[tokio::test]
    async fn a_missing_fails() {
        let (result, _) = verify_with(FakeLookup::default().txt(&[VALUE]), user_domain(), false).await;
        assert_failed(&result, VerificationReason::ARecordMissing);
    }

    #[tokio::test]
    async fn a_only_other_addresses_fails() {
        let lookup = FakeLookup::default().txt(&[VALUE]).a(&["198.51.100.1"]);
        let (result, _) = verify_with(lookup, user_domain(), false).await;
        assert_failed(&result, VerificationReason::ARecordInvalid);
    }

    #[tokio::test]
    async fn a_timeout_fails() {
        let lookup = FakeLookup::default().txt(&[VALUE]).a_err(LookupError::Timeout);
        let (result, _) = verify_with(lookup, user_domain(), false).await;
        assert_failed(&result, VerificationReason::DnsTimeout);
    }

    // AAAA records

    #[tokio::test]
    async fn aaaa_skipped_when_ipv6_not_configured() {
        let lookup = passing().aaaa(&["2001:db8::99"]);
        let (result, queries) = verify_with(lookup, user_domain(), false).await;
        assert_eq!(result.status, VerificationStatus::Verified);
        assert!(!queries.iter().any(|q| q.starts_with("AAAA")), "{queries:?}");
    }

    #[tokio::test]
    async fn aaaa_none_passes() {
        let (result, _) = verify_with(passing(), user_domain(), true).await;
        assert_eq!(result.status, VerificationStatus::Verified);
    }

    #[tokio::test]
    async fn aaaa_one_allowed_passes() {
        let lookup = passing().aaaa(&["2001:db8::99", "2001:db8::10"]);
        let (result, _) = verify_with(lookup, user_domain(), true).await;
        assert_eq!(result.status, VerificationStatus::Verified);
    }

    #[tokio::test]
    async fn aaaa_only_other_addresses_fails() {
        let lookup = passing().aaaa(&["2001:db8::99"]);
        let (result, _) = verify_with(lookup, user_domain(), true).await;
        assert_failed(&result, VerificationReason::AaaaRecordInvalid);
    }

    // Order

    #[tokio::test]
    async fn txt_failure_stops_before_address_checks() {
        let (result, queries) = verify_with(FakeLookup::default().a(&["203.0.113.10"]), user_domain(), true).await;
        assert_failed(&result, VerificationReason::TxtRecordMissing);
        assert_eq!(queries, vec![format!("TXT {TXT_NAME}")]);
    }

    #[tokio::test]
    async fn a_failure_stops_before_aaaa() {
        let lookup = FakeLookup::default().txt(&[VALUE]).a(&["198.51.100.1"]);
        let (result, queries) = verify_with(lookup, user_domain(), true).await;
        assert_failed(&result, VerificationReason::ARecordInvalid);
        assert_eq!(queries, vec![format!("TXT {TXT_NAME}"), format!("A {NAME}")]);
    }

    #[tokio::test]
    async fn checks_run_in_order_txt_a_aaaa() {
        let (_, queries) = verify_with(passing(), user_domain(), true).await;
        assert_eq!(
            queries,
            vec![format!("TXT {TXT_NAME}"), format!("A {NAME}"), format!("AAAA {NAME}")]
        );
    }

    // CNAME records, with the real lookup

    use hickory_resolver::config::{ConnectionConfig, NameServerConfig};
    use hickory_resolver::proto::op::{Message, ResponseCode};
    use hickory_resolver::proto::rr::{rdata, Name, Record, RecordType};

    /// Answers like a public DNS server: a CNAME along with the records of
    /// the name it leads to. The TXT record always proves the ownership.
    async fn dns_server(cname: &'static str, addresses: &'static [&'static str]) -> HickoryLookup {
        let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let mut connection = ConnectionConfig::udp();
        connection.port = socket.local_addr().unwrap().port();
        tokio::spawn(async move {
            let mut buffer = [0; 1500];
            loop {
                let (length, client) = socket.recv_from(&mut buffer).await.unwrap();
                let query = Message::from_vec(&buffer[..length]).unwrap();
                let mut answer = query.clone().into_response();
                answer.metadata.recursion_available = true;
                answer.metadata.response_code = ResponseCode::NoError;
                let asked = &query.queries[0];
                let target = Name::from_ascii(cname).unwrap();
                if asked.query_type() == RecordType::TXT {
                    let txt = RData::TXT(rdata::TXT::try_new([VALUE.as_bytes()].into_iter()).unwrap());
                    answer.add_answer(Record::from_rdata(asked.name().clone(), 60, txt));
                } else {
                    let to = RData::CNAME(rdata::CNAME(target.clone()));
                    answer.add_answer(Record::from_rdata(asked.name().clone(), 60, to));
                    if asked.query_type() == RecordType::A {
                        for address in addresses {
                            let a = RData::A(rdata::A(address.parse().unwrap()));
                            answer.add_answer(Record::from_rdata(target.clone(), 60, a));
                        }
                    }
                }
                socket.send_to(&answer.to_vec().unwrap(), client).await.unwrap();
            }
        });
        let server = NameServerConfig::new("127.0.0.1".parse().unwrap(), true, vec![connection]);
        HickoryLookup::with_servers(ResolverConfig::from_parts(None, vec![], vec![server])).unwrap()
    }

    #[tokio::test]
    async fn a_cname_counts_by_the_addresses_it_leads_to() {
        for (cname, addresses, expected) in [
            ("links.example.net.", &["203.0.113.10"][..], VerificationReason::TxtRecordValid),
            ("shop.example.org.", &["198.51.100.1"][..], VerificationReason::ARecordInvalid),
            ("gone.example.net.", &[][..], VerificationReason::ARecordMissing),
        ] {
            let settings = dns_settings(vec!["203.0.113.10"], vec!["2001:db8::10"]);
            let verifier = DnsVerifier::with_lookup(&settings, Arc::new(dns_server(cname, addresses).await));
            let result = verifier.verify(&user_domain()).await;
            assert_eq!(result.reason, expected, "{cname}");
            assert_eq!(result.status == VerificationStatus::Verified, cname == "links.example.net.");
        }
    }
}
