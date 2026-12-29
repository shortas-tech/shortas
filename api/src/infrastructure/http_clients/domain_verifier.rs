//! Domain Verifier API client.
//!
//! Registers domains so domain-verifier's background worker can keep
//! checking their DNS records (TXT ownership proof + A/AAAA pointing at
//! the right IPs) and reports status back over RabbitMQ.

use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::domain::entities::RouteDomain;
use crate::settings::DomainVerifierSettings;

#[derive(Debug, Clone, Serialize)]
struct CreateDomainRequest {
    id: String,
    name: String,
    owner_id: String,
    /// Value the TXT challenge record must hold. `None` for shared domains.
    #[serde(skip_serializing_if = "Option::is_none")]
    txt_challenge_value: Option<String>,
    /// Shared domains (from the administrators' setting; users cannot make a
    /// domain shared) are verified without DNS checks.
    skip_dns_checks: bool,
}

impl From<&RouteDomain> for CreateDomainRequest {
    fn from(domain: &RouteDomain) -> Self {
        Self {
            id: domain.id.to_string(),
            name: domain.name.clone(),
            owner_id: domain.owner_id.clone(),
            txt_challenge_value: domain.txt_challenge_value.clone(),
            skip_dns_checks: domain.is_shared,
        }
    }
}

/// DNS records a custom domain must have, as configured on domain-verifier
/// (its `[dns]` section / `APP__DNS__*` env). domain-verifier is the single
/// source of truth: it's also what checks these, so showing anything else in
/// the dashboard would tell users to set records that then fail verification.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct DnsConfig {
    pub txt_record_name: String,
    pub allowed_ipv4: Vec<String>,
    #[serde(default)]
    pub allowed_ipv6: Vec<String>,
    /// The name a domain's CNAME record should point at, if there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_name: Option<String>,
}

/// Domain Verifier API client.
pub struct DomainVerifierClient {
    client: Client,
    base_url: String,
}

impl DomainVerifierClient {
    /// Create a new Domain Verifier client.
    pub fn new(settings: &DomainVerifierSettings) -> anyhow::Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_millis(settings.timeout_ms))
            .build()?;

        Ok(Self {
            client,
            base_url: settings.base_url.clone(),
        })
    }

    /// Register a domain for ongoing DNS verification. Idempotent: domain-verifier
    /// keys the conflict check on (name, owner_id), so calling this again for a
    /// domain it already knows about is a no-op, not an error.
    pub async fn register_domain(&self, domain: &RouteDomain) -> anyhow::Result<()> {
        let url = format!("{}/v1/domains", self.base_url);
        let body = CreateDomainRequest::from(domain);

        let response = self.client.post(&url).json(&body).send().await?;

        if !response.status().is_success() && response.status() != StatusCode::CONFLICT {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            anyhow::bail!("Domain Verifier API error: {} - {}", status, text);
        }

        Ok(())
    }

    /// Stop verifying a domain. A domain domain-verifier doesn't know is
    /// already removed, so 404 counts as success.
    pub async fn remove_domain(&self, id: &str) -> anyhow::Result<()> {
        let url = format!("{}/v1/domains/{}", self.base_url, id);
        let response = self.client.delete(&url).send().await?;

        if !response.status().is_success() && response.status() != StatusCode::NOT_FOUND {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            anyhow::bail!("Domain Verifier API error: {} - {}", status, text);
        }

        Ok(())
    }

    /// Trigger an immediate DNS verification check instead of waiting for
    /// domain-verifier's next poll cycle. The domain must already be
    /// registered (see `register_domain`) or this 404s.
    pub async fn trigger_verification(&self, id: &str) -> anyhow::Result<()> {
        let url = format!("{}/v1/domains/{}/verify", self.base_url, id);
        let response = self.client.post(&url).send().await?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            anyhow::bail!("Domain Verifier API error: {} - {}", status, text);
        }

        Ok(())
    }

    /// Fetch the DNS records (TXT name + allowed A/AAAA IPs) domains must use.
    pub async fn get_dns_config(&self) -> anyhow::Result<DnsConfig> {
        let url = format!("{}/v1/dns-config", self.base_url);
        let response = self.client.get(&url).send().await?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            anyhow::bail!("Domain Verifier API error: {} - {}", status, text);
        }

        Ok(response.json().await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn domain() -> RouteDomain {
        RouteDomain::new("example.com".into(), "owner-1".into())
    }

    fn test_client(base_url: String) -> DomainVerifierClient {
        DomainVerifierClient::new(&DomainVerifierSettings { base_url, timeout_ms: 5000, txt_secret: String::new() }).unwrap()
    }

    #[tokio::test]
    async fn test_register_domain_success() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/domains"))
            .respond_with(ResponseTemplate::new(201))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        client.register_domain(&domain()).await.unwrap();
    }

    #[tokio::test]
    async fn test_register_user_domain_sends_challenge_value() {
        let mut d = domain();
        d.txt_challenge_value = Some("shortas-verify=0123456789abcdef0123456789abcdef".into());
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/domains"))
            .and(body_json(serde_json::json!({
                "id": d.id.to_string(),
                "name": "example.com",
                "owner_id": "owner-1",
                "txt_challenge_value": "shortas-verify=0123456789abcdef0123456789abcdef",
                "skip_dns_checks": false
            })))
            .respond_with(ResponseTemplate::new(201))
            .expect(1)
            .mount(&server)
            .await;

        test_client(server.uri()).register_domain(&d).await.unwrap();
    }

    #[tokio::test]
    async fn test_register_shared_domain_skips_dns_checks() {
        let d = RouteDomain { is_shared: true, ..RouteDomain::new("shortas.space".into(), "__system__".into()) };
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/domains"))
            .and(body_json(serde_json::json!({
                "id": d.id.to_string(),
                "name": "shortas.space",
                "owner_id": "__system__",
                "skip_dns_checks": true
            })))
            .respond_with(ResponseTemplate::new(201))
            .expect(1)
            .mount(&server)
            .await;

        test_client(server.uri()).register_domain(&d).await.unwrap();
    }

    #[tokio::test]
    async fn test_register_domain_treats_conflict_as_success() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/domains"))
            .respond_with(ResponseTemplate::new(409))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let result = client.register_domain(&domain()).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_register_domain_errors_on_other_failure() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let err = client.register_domain(&domain()).await.unwrap_err();
        assert!(err.to_string().contains("500"));
    }

    #[tokio::test]
    async fn test_remove_domain_success() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/v1/domains/d1"))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;

        test_client(server.uri()).remove_domain("d1").await.unwrap();
    }

    #[tokio::test]
    async fn test_remove_domain_treats_404_as_success() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        test_client(server.uri()).remove_domain("unknown").await.unwrap();
    }

    #[tokio::test]
    async fn test_remove_domain_errors_on_other_failure() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;

        let err = test_client(server.uri()).remove_domain("d1").await.unwrap_err();
        assert!(err.to_string().contains("500"));
    }

    #[tokio::test]
    async fn test_trigger_verification_success() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/domains/d1/verify"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        client.trigger_verification("d1").await.unwrap();
    }

    #[tokio::test]
    async fn test_trigger_verification_errors_when_domain_unregistered() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let err = client.trigger_verification("unknown").await.unwrap_err();
        assert!(err.to_string().contains("404"));
    }

    #[tokio::test]
    async fn test_get_dns_config_returns_all_ips() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/dns-config"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "txt_record_name": "_shortas-domain-challenge",
                "allowed_ipv4": ["203.0.113.10", "203.0.113.11"],
                "allowed_ipv6": []
            })))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let cfg = client.get_dns_config().await.unwrap();
        assert_eq!(cfg.allowed_ipv4, vec!["203.0.113.10", "203.0.113.11"]);

        // Passed on to the dashboard in the same form.
        let json = serde_json::to_value(&cfg).unwrap();
        assert_eq!(json["txt_record_name"], "_shortas-domain-challenge");
        assert_eq!(json["allowed_ipv4"][1], "203.0.113.11");
        assert!(json.get("target_name").is_none(), "an older domain-verifier sends none");
    }

    #[tokio::test]
    async fn the_target_name_is_passed_on() {
        let sent = serde_json::json!({
            "txt_record_name": "_c", "allowed_ipv4": ["203.0.113.10"], "allowed_ipv6": [],
            "target_name": "links.example.net"
        });
        let server = MockServer::start().await;
        Mock::given(path("/v1/dns-config"))
            .respond_with(ResponseTemplate::new(200).set_body_json(&sent))
            .mount(&server)
            .await;

        let cfg = test_client(server.uri()).get_dns_config().await.unwrap();
        assert_eq!(serde_json::to_value(&cfg).unwrap(), sent);
    }

    #[tokio::test]
    async fn test_get_dns_config_errors_on_failure() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        assert!(client.get_dns_config().await.is_err());
    }
}
