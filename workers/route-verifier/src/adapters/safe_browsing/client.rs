use anyhow::{bail, Context, Result};
use reqwest::Client;
use serde::Deserialize;
use std::time::Duration;
use tracing::{debug, info, warn};
use url::Url;

use crate::settings::SafeBrowsingSettings;

#[derive(Clone)]
pub struct SafeBrowsingClient {
    client: Client,
    base_url: String,
    self_test_url: String,
}

/// Response format from gglsbl-rest API
#[derive(Debug, Deserialize)]
struct GglsblResponse {
    matches: Vec<GglsblMatch>,
    #[serde(default)]
    url: Option<String>,
}

/// Match entry from gglsbl-rest
#[derive(Debug, Deserialize)]
struct GglsblMatch {
    platform: String,
    threat: String,
    threat_entry: String,
}

#[derive(Debug, Clone)]
pub struct ThreatMatch {
    pub threat_type: String,
    pub platform_type: String,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct SafeBrowsingResult {
    pub is_safe: bool,
    pub threats: Vec<ThreatMatch>,
    pub checked_url: Option<String>,
}

impl SafeBrowsingResult {
    pub fn safe() -> Self {
        Self {
            is_safe: true,
            threats: Vec::new(),
            checked_url: None,
        }
    }

    pub fn unsafe_with_threats(threats: Vec<ThreatMatch>, url: Option<String>) -> Self {
        Self {
            is_safe: false,
            threats,
            checked_url: url,
        }
    }

    pub fn first_threat_type(&self) -> Option<&str> {
        self.threats.first().map(|t| t.threat_type.as_str())
    }

    pub fn first_threat_url(&self) -> Option<&str> {
        self.checked_url.as_deref().or_else(|| {
            self.threats.first().map(|t| t.url.as_str())
        })
    }
}

impl SafeBrowsingClient {
    pub fn new(settings: &SafeBrowsingSettings) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(settings.timeout_seconds))
            .build()
            .expect("Failed to create HTTP client");

        Self {
            client,
            base_url: settings.base_url.clone(),
            self_test_url: settings.self_test_url.clone(),
        }
    }

    /// Confirm that lookups work by checking a URL that is always on the threat
    /// list. With an invalid API key or no downloaded lists, the service answers
    /// every lookup with "not found", which looks the same as "safe".
    pub async fn confirm_ready(&self) -> Result<()> {
        let result = self.check_url(&self.self_test_url).await?;
        if result.is_safe {
            bail!("the test URL {} was not reported as a threat", self.self_test_url);
        }
        Ok(())
    }

    /// Look up a web address. An error means the lookup couldn't be completed
    /// and says nothing about whether the address is safe.
    async fn check_url(&self, url: &str) -> Result<SafeBrowsingResult> {
        // Build the lookup URL with properly percent-encoded URL parameter
        let base_url = self.base_url.trim_end_matches('/');
        // Encode the URL to ensure all special chars (including :) are percent-encoded
        let encoded_url = urlencoding::encode(url);
        let lookup_url = Url::parse(&format!("{}/gglsbl/v1/lookup/{}", base_url, encoded_url))?;

        debug!("Checking URL against Safe Browsing: {} -> {}", url, lookup_url);

        let response = self
            .client
            .get(lookup_url)
            .send()
            .await
            .map_err(|e| e.without_url())
            .context("Safe Browsing lookup failed")?;
        let status = response.status();

        if status == reqwest::StatusCode::NOT_FOUND {
            // 404 means URL is not in threat lists (safe)
            debug!("URL {} is safe (not in threat lists)", url);
            return Ok(SafeBrowsingResult::safe());
        }
        if !status.is_success() {
            bail!("Safe Browsing lookup returned status {}", status);
        }

        let body: GglsblResponse = response
            .json()
            .await
            .map_err(|e| e.without_url())
            .context("Safe Browsing lookup returned an unexpected body")?;
        if body.matches.is_empty() {
            return Ok(SafeBrowsingResult::safe());
        }

        let threats: Vec<ThreatMatch> = body
            .matches
            .into_iter()
            .map(|m| ThreatMatch {
                threat_type: m.threat,
                platform_type: m.platform,
                url: body.url.clone().unwrap_or_else(|| url.to_string()),
            })
            .collect();
        info!(
            "URL {} flagged as unsafe: {} threats detected ({:?})",
            url,
            threats.len(),
            threats.first().map(|t| &t.threat_type)
        );
        Ok(SafeBrowsingResult::unsafe_with_threats(threats, body.url))
    }

    /// Check a route's destinations. One unsafe destination makes the route
    /// unsafe, even if other lookups failed. Otherwise a failed lookup is an
    /// error: the check is incomplete and must be repeated. Destinations that
    /// aren't web addresses (e.g. app links) can't be looked up and are skipped.
    pub async fn check_urls(&self, urls: &[String]) -> Result<SafeBrowsingResult> {
        let mut failure = None;
        for url in urls.iter().filter(|url| is_web_address(url)) {
            match self.check_url(url).await {
                Ok(result) if !result.is_safe => return Ok(result),
                Ok(_) => {}
                Err(e) => {
                    warn!("Couldn't check a destination: {:#}", e);
                    failure.get_or_insert(e);
                }
            }
        }
        match failure {
            Some(e) => Err(e),
            None => Ok(SafeBrowsingResult::safe()),
        }
    }
}

fn is_web_address(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn test_safe_browsing_result_safe() {
        let result = SafeBrowsingResult::safe();
        assert!(result.is_safe);
        assert!(result.threats.is_empty());
        assert!(result.first_threat_type().is_none());
    }

    #[test]
    fn test_safe_browsing_result_unsafe() {
        let threats = vec![ThreatMatch {
            threat_type: "MALWARE".to_string(),
            platform_type: "ANY_PLATFORM".to_string(),
            url: "https://malware.example.com".to_string(),
        }];

        let result = SafeBrowsingResult::unsafe_with_threats(threats, Some("https://malware.example.com".to_string()));
        assert!(!result.is_safe);
        assert_eq!(result.threats.len(), 1);
        assert_eq!(result.first_threat_type(), Some("MALWARE"));
        assert_eq!(
            result.first_threat_url(),
            Some("https://malware.example.com")
        );
    }

    #[test]
    fn test_parse_gglsbl_response() {
        let json = r#"{
            "matches": [
                {"platform": "WINDOWS", "threat": "MALWARE", "threat_entry": "URL"},
                {"platform": "LINUX", "threat": "MALWARE", "threat_entry": "URL"}
            ],
            "url": "http://example.com/malware"
        }"#;

        let response: GglsblResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.matches.len(), 2);
        assert_eq!(response.url, Some("http://example.com/malware".to_string()));
    }

    fn test_client(base_url: String) -> SafeBrowsingClient {
        SafeBrowsingClient::new(&SafeBrowsingSettings {
            base_url,
            timeout_seconds: 1,
            self_test_url: TEST_URL.to_string(),
        })
    }

    const TEST_URL: &str = "http://test.example.com/malware";
    const MATCH: &str = r#"{"matches":[{"platform":"ANY_PLATFORM","threat":"MALWARE","threat_entry":"URL"}],"url":"https://bad.example.com"}"#;

    fn urls(urls: &[&str]) -> Vec<String> {
        urls.iter().map(|u| u.to_string()).collect()
    }

    /// Answers every lookup the same way.
    async fn server_answering(response: ResponseTemplate) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("GET")).respond_with(response).mount(&server).await;
        server
    }

    /// Answers the lookup of one URL; every other lookup gets a 404.
    async fn answer_for(server: &MockServer, url: &str, response: ResponseTemplate) {
        Mock::given(method("GET"))
            .and(path(format!("/gglsbl/v1/lookup/{}", urlencoding::encode(url))))
            .respond_with(response)
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn not_on_the_list_is_safe() {
        let server = server_answering(ResponseTemplate::new(404)).await;
        assert!(test_client(server.uri()).check_url("https://example.com").await.unwrap().is_safe);
    }

    #[tokio::test]
    async fn no_matches_is_safe() {
        let server = server_answering(ResponseTemplate::new(200).set_body_string(r#"{"matches":[]}"#)).await;
        assert!(test_client(server.uri()).check_url("https://example.com").await.unwrap().is_safe);
    }

    #[tokio::test]
    async fn a_match_is_unsafe() {
        let server = server_answering(ResponseTemplate::new(200).set_body_string(MATCH)).await;
        let result = test_client(server.uri()).check_url("https://bad.example.com").await.unwrap();
        assert!(!result.is_safe);
        assert_eq!(result.first_threat_type(), Some("MALWARE"));
    }

    #[tokio::test]
    async fn error_status_is_an_error() {
        let server = server_answering(ResponseTemplate::new(500)).await;
        assert!(test_client(server.uri()).check_url("https://example.com").await.is_err());
    }

    #[tokio::test]
    async fn unreadable_body_is_an_error() {
        for body in ["", "null", "{}", "not json"] {
            let server = server_answering(ResponseTemplate::new(200).set_body_string(body)).await;
            let result = test_client(server.uri()).check_url("https://example.com").await;
            assert!(result.is_err(), "body {body:?} must not pass as safe");
        }
    }

    #[tokio::test]
    async fn timeout_is_an_error() {
        let server = server_answering(ResponseTemplate::new(404).set_delay(Duration::from_secs(3))).await;
        assert!(test_client(server.uri()).check_url("https://example.com").await.is_err());
    }

    #[tokio::test]
    async fn refused_connection_is_an_error() {
        let client = test_client("http://127.0.0.1:1".to_string());
        assert!(client.check_url("https://example.com").await.is_err());
    }

    #[tokio::test]
    async fn route_is_safe_when_all_destinations_are() {
        let server = server_answering(ResponseTemplate::new(404)).await;
        let result = test_client(server.uri())
            .check_urls(&urls(&["https://a.example.com", "https://b.example.com"]))
            .await;
        assert!(result.unwrap().is_safe);
    }

    #[tokio::test]
    async fn threat_wins_over_an_earlier_failure() {
        let server = MockServer::start().await;
        answer_for(&server, "https://broken.example.com", ResponseTemplate::new(500)).await;
        answer_for(&server, "https://bad.example.com", ResponseTemplate::new(200).set_body_string(MATCH)).await;

        let result = test_client(server.uri())
            .check_urls(&urls(&["https://broken.example.com", "https://bad.example.com"]))
            .await;
        assert!(!result.unwrap().is_safe);
    }

    #[tokio::test]
    async fn failure_without_a_threat_is_incomplete() {
        let server = MockServer::start().await;
        answer_for(&server, "https://broken.example.com", ResponseTemplate::new(500)).await;

        let result = test_client(server.uri())
            .check_urls(&urls(&["https://broken.example.com", "https://good.example.com"]))
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn app_links_are_skipped() {
        let server = MockServer::start().await;
        answer_for(&server, "https://bad.example.com", ResponseTemplate::new(200).set_body_string(MATCH)).await;
        let client = test_client(server.uri());

        let result = client.check_urls(&urls(&["myapp://open", "https://bad.example.com"])).await;
        assert!(!result.unwrap().is_safe);

        // Nothing to look up, so an unreachable service doesn't matter.
        let offline = test_client("http://127.0.0.1:1".to_string());
        assert!(offline.check_urls(&urls(&["myapp://open", "not a url"])).await.unwrap().is_safe);
    }

    #[tokio::test]
    async fn ready_only_when_the_test_url_is_flagged() {
        let flagged = MockServer::start().await;
        answer_for(&flagged, TEST_URL, ResponseTemplate::new(200).set_body_string(MATCH)).await;
        assert!(test_client(flagged.uri()).confirm_ready().await.is_ok());

        // Empty lists: every lookup answers "not found".
        let empty = server_answering(ResponseTemplate::new(404)).await;
        assert!(test_client(empty.uri()).confirm_ready().await.is_err());

        let failing = server_answering(ResponseTemplate::new(500)).await;
        assert!(test_client(failing.uri()).confirm_ready().await.is_err());
    }
}
