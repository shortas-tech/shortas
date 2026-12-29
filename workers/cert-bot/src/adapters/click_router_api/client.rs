use anyhow::Result;
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::settings::ClickRouterApiSettings;

#[derive(Clone)]
pub struct ClickRouterApiClient {
    client: Client,
    base_url: String,
}

#[derive(Serialize)]
struct ChallengeRequest {
    key_authorization: String,
}

#[derive(Serialize)]
struct CertificateRequest {
    key: String,
    cert: String,
    ocsp_resp: String,
}

#[derive(Deserialize)]
pub struct CertificateResponse {
    #[cfg_attr(not(test), allow(dead_code))] // only its tests use it
    pub key: String,
    pub cert: String,
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
}

impl CertificateResponse {
    /// Expiry of the certificate: the API's `expires_at` if present,
    /// otherwise the leaf certificate's notAfter parsed from the PEM.
    pub fn expiry(&self) -> Option<DateTime<Utc>> {
        self.expires_at.or_else(|| certificate_expiry(&self.cert))
    }
}

/// When the first certificate of a PEM chain expires.
pub fn certificate_expiry(chain: &str) -> Option<DateTime<Utc>> {
    let (_, pem) = x509_parser::pem::parse_x509_pem(chain.as_bytes()).ok()?;
    let cert = pem.parse_x509().ok()?;
    DateTime::from_timestamp(cert.validity().not_after.timestamp(), 0)
}

/// Information about a certificate that needs renewal
#[derive(Debug, Clone)]
pub struct CertificateExpiryInfo {
    pub domain: String,
    pub owner_id: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
}

impl ClickRouterApiClient {
    pub fn new(settings: &ClickRouterApiSettings) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(settings.timeout_seconds))
            .build()?;

        Ok(Self {
            client,
            base_url: settings.base_url.clone(),
        })
    }

    /// Store an ACME challenge for a domain
    pub async fn store_challenge(
        &self,
        domain: &str,
        token: &str,
        key_authorization: &str,
    ) -> Result<()> {
        let url = format!(
            "{}/v1/challenges/{}/{}",
            self.base_url, domain, token
        );

        let request = ChallengeRequest {
            key_authorization: key_authorization.to_string(),
        };

        let response = self.client.put(&url).json(&request).send().await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to store challenge: {} - {}", status, body);
        }

        Ok(())
    }

    /// Delete an ACME challenge of a domain
    pub async fn delete_challenge(&self, domain: &str, token: &str) -> Result<()> {
        let url = format!("{}/v1/challenges/{}/{}", self.base_url, domain, token);

        let response = self.client.delete(&url).send().await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to delete challenge: {} - {}", status, body);
        }

        Ok(())
    }

    /// Store a certificate for a domain
    pub async fn store_certificate(
        &self,
        domain: &str,
        key: &str,
        cert: &str,
    ) -> Result<()> {
        let url = format!("{}/v1/certificates/{}", self.base_url, domain);

        let request = CertificateRequest {
            key: key.to_string(),
            cert: cert.to_string(),
            ocsp_resp: String::new(),
        };

        let response = self.client.post(&url).json(&request).send().await?;

        if !response.status().is_success() {
            // Try PUT if POST fails (certificate might already exist)
            let response = self.client.put(&url).json(&request).send().await?;
            if !response.status().is_success() {
                let status = response.status();
                let body = response.text().await.unwrap_or_default();
                anyhow::bail!("Failed to store certificate: {} - {}", status, body);
            }
        }

        Ok(())
    }

    /// Get a certificate for a domain
    pub async fn get_certificate(&self, domain: &str) -> Result<Option<CertificateResponse>> {
        let url = format!("{}/v1/certificates/{}", self.base_url, domain);

        let response = self.client.get(&url).send().await?;

        if response.status().is_success() {
            Ok(Some(response.json().await?))
        } else if response.status() == reqwest::StatusCode::NOT_FOUND {
            Ok(None)
        } else {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to get certificate: {} - {}", status, body);
        }
    }

    /// Get all certificates that expire before the given date
    /// This requires a new endpoint in click-router-api
    pub async fn get_certificates_expiring_before(
        &self,
        before: DateTime<Utc>,
    ) -> Result<Vec<CertificateExpiryInfo>> {
        let url = format!(
            "{}/v1/certificates?expires_before={}",
            self.base_url,
            before.timestamp()
        );

        let response = self.client.get(&url).send().await?;

        if response.status().is_success() {
            #[derive(Deserialize)]
            struct ExpiringCertificatesResponse {
                certificates: Vec<CertificateExpiryRecord>,
            }

            #[derive(Deserialize)]
            struct CertificateExpiryRecord {
                domain: String,
                owner_id: Option<String>,
                expires_at: Option<DateTime<Utc>>,
            }

            let resp: ExpiringCertificatesResponse = response.json().await?;
            Ok(resp
                .certificates
                .into_iter()
                .map(|c| CertificateExpiryInfo {
                    domain: c.domain,
                    owner_id: c.owner_id,
                    expires_at: c.expires_at,
                })
                .collect())
        } else if response.status() == reqwest::StatusCode::NOT_FOUND {
            // Endpoint might not exist yet, return empty
            Ok(vec![])
        } else {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Failed to get expiring certificates: {} - {}", status, body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn test_client(base_url: String) -> ClickRouterApiClient {
        ClickRouterApiClient::new(&ClickRouterApiSettings { base_url, timeout_seconds: 5 }).unwrap()
    }

    #[tokio::test]
    async fn test_store_challenge_success() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/v1/challenges/example.com/token1"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        client.store_challenge("example.com", "token1", "auth-key").await.unwrap();
    }

    #[tokio::test]
    async fn test_store_challenge_errors_on_failure() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let err = client.store_challenge("example.com", "token1", "auth-key").await.unwrap_err();
        assert!(err.to_string().contains("500"));
    }

    #[tokio::test]
    async fn test_delete_challenge_success() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/v1/challenges/example.com/token1"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        client.delete_challenge("example.com", "token1").await.unwrap();
    }

    #[tokio::test]
    async fn test_store_certificate_falls_back_to_put_when_post_fails() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(409))
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        client.store_certificate("example.com", "key-pem", "cert-pem").await.unwrap();
    }

    #[tokio::test]
    async fn test_store_certificate_errors_when_both_post_and_put_fail() {
        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(ResponseTemplate::new(500)).mount(&server).await;
        Mock::given(method("PUT")).respond_with(ResponseTemplate::new(500)).mount(&server).await;

        let client = test_client(server.uri());
        let err = client.store_certificate("example.com", "key-pem", "cert-pem").await.unwrap_err();
        assert!(err.to_string().contains("500"));
    }

    #[tokio::test]
    async fn test_get_certificate_returns_none_on_404() {
        let server = MockServer::start().await;
        Mock::given(method("GET")).respond_with(ResponseTemplate::new(404)).mount(&server).await;

        let client = test_client(server.uri());
        let result = client.get_certificate("example.com").await.unwrap();
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_get_certificate_returns_some_on_success() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "key": "key-pem",
                "cert": "cert-pem",
                "ocsp_resp": "",
            })))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let result = client.get_certificate("example.com").await.unwrap();
        assert_eq!(result.unwrap().key, "key-pem");
    }

    #[tokio::test]
    async fn test_get_certificates_expiring_before_returns_empty_on_404() {
        let server = MockServer::start().await;
        Mock::given(method("GET")).respond_with(ResponseTemplate::new(404)).mount(&server).await;

        let client = test_client(server.uri());
        let result = client.get_certificates_expiring_before(Utc::now()).await.unwrap();
        assert!(result.is_empty());
    }

    #[tokio::test]
    async fn test_get_certificates_expiring_before_maps_response() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "certificates": [
                    { "domain": "example.com", "owner_id": "owner-1", "expires_at": null }
                ]
            })))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let result = client.get_certificates_expiring_before(Utc::now()).await.unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].domain, "example.com");
        assert_eq!(result[0].owner_id, Some("owner-1".to_string()));
    }
}

#[cfg(test)]
mod expiry_tests {
    use super::*;

    #[test]
    fn expiry_falls_back_to_cert_not_after() {
        let mut params = rcgen::CertificateParams::new(vec!["shrs.online".to_string()]).unwrap();
        params.not_after = rcgen::date_time_ymd(2027, 2, 13);
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = params.self_signed(&key).unwrap();

        let resp = CertificateResponse {
            key: key.serialize_pem(),
            cert: cert.pem(),
            expires_at: None,
        };

        let expiry = resp.expiry().expect("expiry parsed from PEM");
        assert_eq!(expiry.date_naive().to_string(), "2027-02-13");
    }

    #[test]
    fn expiry_none_for_garbage_cert() {
        let resp = CertificateResponse {
            key: String::new(),
            cert: "not a cert".into(),
            expires_at: None,
        };
        assert!(resp.expiry().is_none());
    }
}
