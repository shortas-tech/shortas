//! Click Router API client for route propagation.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;

use crate::domain::entities::{Conversion, Route, RouteStatus, RoutingPolicy};
use crate::domain::traits::CertificateLookup;
use crate::settings::ClickRouterSettings;

/// Route DTO for click-router API communication.
/// Uses the format expected by click-router-api.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ClickRouterRouteDto {
    pub switch: String,
    pub link: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<String>,
    pub dest_format: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttl: Option<u64>,
    pub status: String,
    pub terminal: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<serde_json::Value>,
}

/// Convert snake_case keys to camelCase in a JSON value.
fn to_camel_case(s: &str) -> String {
    let mut result = String::new();
    let mut capitalize_next = false;
    for c in s.chars() {
        if c == '_' {
            capitalize_next = true;
        } else if capitalize_next {
            result.push(c.to_ascii_uppercase());
            capitalize_next = false;
        } else {
            result.push(c);
        }
    }
    result
}

/// Recursively convert all object keys from snake_case to camelCase.
fn convert_keys_to_camel_case(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => {
            let new_map: serde_json::Map<String, serde_json::Value> = map
                .into_iter()
                .map(|(k, v)| (to_camel_case(&k), convert_keys_to_camel_case(v)))
                .collect();
            serde_json::Value::Object(new_map)
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.into_iter().map(convert_keys_to_camel_case).collect())
        }
        other => other,
    }
}

/// Convert RoutingPolicy to click-router-api's expected format (externally tagged).
/// Management API uses `#[serde(tag = "type")]` but click-router expects externally tagged enums.
fn convert_policy_for_click_router(policy: &RoutingPolicy) -> serde_json::Value {
    match policy {
        RoutingPolicy::Basic => json!("Basic"),
        RoutingPolicy::Conditional { conditions } => {
            json!({ "Conditional": conditions })
        }
        RoutingPolicy::Challenge { challenge } => {
            if let Some(ch) = challenge {
                json!({ "Challenge": ch })
            } else {
                json!("Unknown")
            }
        }
        RoutingPolicy::File { file } => {
            if let Some(f) = file {
                json!({ "File": f })
            } else {
                json!("Unknown")
            }
        }
        RoutingPolicy::Mirroring => json!("Mirroring"),
        RoutingPolicy::Unknown => json!("Unknown"),
    }
}

/// The status as click-router-api reads it: `Active`, or `Blocked: <reason>`,
/// which the router passes to its blocked page. A bare `Blocked` is read as
/// blocked for an unknown reason.
fn router_status(status: &RouteStatus) -> String {
    match status.reason() {
        Some(reason) => format!("Blocked: {reason}"),
        None => status.as_str().to_string(),
    }
}

impl From<&Route> for ClickRouterRouteDto {
    fn from(route: &Route) -> Self {
        Self {
            switch: route.switch.clone(),
            link: route.link.clone(),
            dest: route.dest.clone(),
            dest_format: format!("{:?}", route.dest_format),
            code: route.code,
            ttl: route.ttl,
            status: router_status(&route.status),
            terminal: format!("{:?}", route.terminal),
            // Not camelCased: click-router-api's policy types (conditions,
            // challenge, file) use snake_case fields and ignore unknown ones,
            // so renamed keys such as `defaultOperator` were silently dropped.
            policy: Some(convert_policy_for_click_router(&route.policy)),
            properties: serde_json::to_value(&route.properties)
                .ok()
                .map(convert_keys_to_camel_case),
        }
    }
}

/// Click Router API client.
pub struct ClickRouterClient {
    client: Client,
    base_url: String,
}

impl ClickRouterClient {
    /// Create a new Click Router client.
    pub fn new(settings: &ClickRouterSettings) -> anyhow::Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_millis(settings.timeout_ms))
            .build()?;

        Ok(Self {
            client,
            base_url: settings.base_url.clone(),
        })
    }

    /// Build the link format expected by click-router: domain%2Fpath
    fn encode_link(domain: &str, path: &str) -> String {
        format!("{}%2F{}", domain, path)
    }

    /// Upsert a route in the click router using route_id endpoint.
    pub async fn upsert_route(&self, domain: &str, route: &Route) -> anyhow::Result<()> {
        // Use route_id endpoint if available for cleaner updates
        if let Some(ref route_id) = route.properties.route_id {
            let url = format!("{}/v1/routes/{}", self.base_url, route_id);

            // Build DTO with encoded link (domain%2Fpath)
            let mut dto = ClickRouterRouteDto::from(route);
            dto.link = Self::encode_link(domain, &route.link);

            let response = self
                .client
                .put(&url)
                .json(&dto)
                .send()
                .await?;

            if !response.status().is_success() {
                let status = response.status();
                let body = response.text().await.unwrap_or_default();
                anyhow::bail!("Click Router API error: {} - {}", status, body);
            }

            return Ok(());
        }

        // Fallback to switch/domain/path endpoint
        let url = format!(
            "{}/v1/routes/{}/{}/{}",
            self.base_url, route.switch, domain, route.link
        );

        let dto = ClickRouterRouteDto::from(route);

        let response = self
            .client
            .put(&url)
            .json(&dto)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Click Router API error: {} - {}", status, body);
        }

        Ok(())
    }

    /// Delete a route from the click router.
    pub async fn delete_route(&self, domain: &str, link: &str, switch: &str) -> anyhow::Result<()> {
        let url = format!(
            "{}/v1/routes/{}/{}/{}",
            self.base_url, switch, domain, link
        );

        let response = self.client.delete(&url).send().await?;

        if !response.status().is_success() && response.status().as_u16() != 404 {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Click Router API error: {} - {}", status, body);
        }

        Ok(())
    }

    /// Delete a route by route_id.
    pub async fn delete_route_by_id(&self, route_id: &str) -> anyhow::Result<()> {
        let url = format!("{}/v1/routes/{}", self.base_url, route_id);

        let response = self.client.delete(&url).send().await?;

        if !response.status().is_success() && response.status().as_u16() != 404 {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Click Router API error: {} - {}", status, body);
        }

        Ok(())
    }

    /// Get a route from the click router.
    pub async fn get_route(&self, domain: &str, link: &str, switch: &str) -> anyhow::Result<Option<Route>> {
        let url = format!(
            "{}/v1/routes/{}/{}/{}",
            self.base_url, switch, domain, link
        );

        let response = self.client.get(&url).send().await?;

        if response.status().as_u16() == 404 {
            return Ok(None);
        }

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Click Router API error: {} - {}", status, body);
        }

        let route: Route = response.json().await?;
        Ok(Some(route))
    }

    /// Bulk upsert routes.
    pub async fn bulk_upsert(&self, domain: &str, routes: &[Route]) -> anyhow::Result<()> {
        let url = format!("{}/v1/routes/bulk", self.base_url);

        // The router keys routes by `domain%2Flink`, as upsert_route sends
        // them: a bare link would be stored where no request looks it up.
        let dtos: Vec<ClickRouterRouteDto> = routes
            .iter()
            .map(|route| {
                let mut dto = ClickRouterRouteDto::from(route);
                dto.link = Self::encode_link(domain, &route.link);
                dto
            })
            .collect();

        let response = self
            .client
            .put(&url)
            .json(&dtos)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Click Router API error: {} - {}", status, body);
        }

        Ok(())
    }

    /// Bulk delete routes.
    pub async fn bulk_delete(&self, domain: &str, routes: &[(String, String)]) -> anyhow::Result<()> {
        for (link, switch) in routes {
            self.delete_route(domain, link, switch).await?;
        }
        Ok(())
    }

    /// Send a conversion's definition. Older versions are ignored there.
    pub async fn put_conversion(&self, conversion: &Conversion) -> anyhow::Result<()> {
        let url = format!("{}/v1/conversions/{}", self.base_url, conversion.public_key);
        let definition = &conversion.definition;
        let last = definition.steps.len().saturating_sub(1);
        let steps: Vec<_> = definition
            .steps
            .iter()
            .enumerate()
            .map(|(order, step)| {
                json!({
                    "key": step.key,
                    "order": order,
                    "isFinal": order == last,
                    "defaultValue": step.default_value,
                })
            })
            .collect();

        let response = self
            .client
            .put(&url)
            .json(&json!({
                "publicKey": conversion.public_key,
                "conversionId": conversion.id,
                "workspaceId": conversion.workspace_id,
                "version": conversion.version,
                "active": conversion.is_live(),
                "secretHash": conversion.secret_hash,
                "currency": definition.currency,
                "windowDays": definition.window_days,
                "counting": definition.counting,
                "allowedOrigins": definition.allowed_origins,
                "serverValuesOnly": definition.server_values_only,
                "steps": steps,
                "routeFilter": definition.route_filter,
            }))
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Click Router API error: {} - {}", status, body);
        }

        Ok(())
    }

    /// Stop a conversion that no longer exists, for good.
    pub async fn delete_conversion(&self, public_key: &str) -> anyhow::Result<()> {
        let url = format!("{}/v1/conversions/{}", self.base_url, public_key);
        let response = self.client.delete(&url).send().await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Click Router API error: {} - {}", status, body);
        }

        Ok(())
    }

    /// Health check.
    pub async fn health_check(&self) -> anyhow::Result<bool> {
        let url = format!("{}/public/health", self.base_url);
        let response = self.client.get(&url).send().await?;
        Ok(response.status().is_success())
    }

    /// Set a domain's custom index/404 pages. Goes through click-router-api's
    /// dedicated custom-pages endpoint rather than the general routes API,
    /// which deliberately refuses writes to the internal switch these use.
    /// A `None` URL clears that page back to the global default (the
    /// endpoint always applies both fields, never leaves one untouched).
    pub async fn set_custom_pages(
        &self,
        domain: &str,
        index_url: Option<&str>,
        not_found_url: Option<&str>,
    ) -> anyhow::Result<()> {
        let url = format!("{}/v1/domains/{}/custom-pages", self.base_url, domain);

        let response = self
            .client
            .put(&url)
            .json(&json!({
                "indexUrl": index_url,
                "notFoundUrl": not_found_url,
            }))
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Click Router API error: {} - {}", status, body);
        }

        Ok(())
    }

    /// Clear a domain's custom index/404 pages back to the global defaults.
    pub async fn clear_custom_pages(&self, domain: &str) -> anyhow::Result<()> {
        let url = format!("{}/v1/domains/{}/custom-pages", self.base_url, domain);

        let response = self.client.delete(&url).send().await?;

        if !response.status().is_success() && response.status().as_u16() != 404 {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Click Router API error: {} - {}", status, body);
        }

        Ok(())
    }
}

#[async_trait]
impl CertificateLookup for ClickRouterClient {
    async fn certificate_expiry(&self, domain: &str) -> anyhow::Result<Option<DateTime<Utc>>> {
        #[derive(Deserialize)]
        struct CertificateStatus {
            expires_at: Option<DateTime<Utc>>,
        }

        let url = format!("{}/v1/certificates/{}/status", self.base_url, domain);
        let response = self.client.get(&url).send().await?;

        if response.status().as_u16() == 404 {
            return Ok(None);
        }
        if !response.status().is_success() {
            anyhow::bail!("Click Router API error: {}", response.status());
        }

        Ok(response.json::<CertificateStatus>().await?.expires_at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::{
        ChallengeRouting, Condition, ConditionalRouting, DestinationFormat, FileRouting,
        RouteProperties, RouteStatus, RoutingTerminal,
    };
    use uuid::Uuid;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// click-router-api reads `Blocked: <reason>` and hands the reason to the
    /// blocked page; a bare `Blocked` loses it.
    #[test]
    fn blocked_routes_are_sent_with_their_reason() {
        use crate::domain::entities::BlockedReason;
        let status = |s: RouteStatus| ClickRouterRouteDto::from(&Route { status: s, ..Default::default() }).status;
        assert_eq!(status(RouteStatus::Active), "Active");
        assert_eq!(status(RouteStatus::Blocked(BlockedReason::Reasoned("admin".into()))), "Blocked: admin");
        assert_eq!(status(RouteStatus::Blocked(BlockedReason::Reasoned("MALWARE".into()))), "Blocked: MALWARE");
        assert_eq!(status(RouteStatus::Blocked(BlockedReason::Unknown)), "Blocked");
    }

    fn test_client(base_url: String) -> ClickRouterClient {
        ClickRouterClient::new(&ClickRouterSettings { base_url, timeout_ms: 5000 }).unwrap()
    }

    fn sample_route() -> Route {
        Route {
            id: Uuid::new_v4(),
            switch: "main".to_string(),
            link: "abc123".to_string(),
            dest: Some("https://example.com".to_string()),
            dest_format: DestinationFormat::Http,
            code: None,
            ttl: None,
            status: RouteStatus::Active,
            terminal: RoutingTerminal::External,
            policy: RoutingPolicy::Basic,
            properties: RouteProperties::default(),
            domain_id: None,
            ..Default::default()
        }
    }

    // --- pure helpers ---

    #[test]
    fn test_route_dto_sends_link_preview_fields_in_camel_case() {
        let mut route = sample_route();
        route.properties.opengraph = true;
        route.properties.og_title = Some("Spring sale".to_string());
        route.properties.og_description = Some("Everything 20% off".to_string());
        route.properties.og_image_url = Some("https://cdn.example.com/card.png".to_string());
        let props = ClickRouterRouteDto::from(&route).properties.unwrap();
        assert_eq!(props["ogTitle"], "Spring sale");
        assert_eq!(props["ogDescription"], "Everything 20% off");
        assert_eq!(props["ogImageUrl"], "https://cdn.example.com/card.png");
    }

    #[test]
    fn test_encode_link() {
        assert_eq!(ClickRouterClient::encode_link("example.com", "abc"), "example.com%2Fabc");
    }

    #[test]
    fn test_to_camel_case() {
        assert_eq!(to_camel_case("dest_format"), "destFormat");
        assert_eq!(to_camel_case("owner_id"), "ownerId");
        assert_eq!(to_camel_case("plain"), "plain");
        assert_eq!(to_camel_case("a_b_c"), "aBC");
    }

    #[test]
    fn test_convert_keys_to_camel_case_nested() {
        let input = json!({
            "owner_id": "u1",
            "nested_obj": { "route_id": "r1" },
            "a_list": [ { "domain_id": "d1" } ],
        });
        let converted = convert_keys_to_camel_case(input);
        assert_eq!(converted["ownerId"], json!("u1"));
        assert_eq!(converted["nestedObj"]["routeId"], json!("r1"));
        assert_eq!(converted["aList"][0]["domainId"], json!("d1"));
    }

    #[test]
    fn test_convert_policy_for_click_router_variants() {
        assert_eq!(convert_policy_for_click_router(&RoutingPolicy::Basic), json!("Basic"));
        assert_eq!(convert_policy_for_click_router(&RoutingPolicy::Mirroring), json!("Mirroring"));
        assert_eq!(convert_policy_for_click_router(&RoutingPolicy::Unknown), json!("Unknown"));

        let challenge = RoutingPolicy::Challenge {
            challenge: Some(ChallengeRouting { key: "k".into(), source: "recaptcha".into(), challenge_type: "v2".into() }),
        };
        assert_eq!(convert_policy_for_click_router(&challenge)["Challenge"]["key"], json!("k"));

        let no_challenge = RoutingPolicy::Challenge { challenge: None };
        assert_eq!(convert_policy_for_click_router(&no_challenge), json!("Unknown"));

        let file = RoutingPolicy::File { file: Some(FileRouting { content_type: "image/png".into() }) };
        assert_eq!(convert_policy_for_click_router(&file)["File"]["content_type"], json!("image/png"));

        let no_file = RoutingPolicy::File { file: None };
        assert_eq!(convert_policy_for_click_router(&no_file), json!("Unknown"));

        let conditional = RoutingPolicy::Conditional {
            conditions: vec![ConditionalRouting { key: "mobile".into(), condition: Condition::default(), dest: None }],
        };
        assert_eq!(convert_policy_for_click_router(&conditional)["Conditional"][0]["key"], json!("mobile"));
    }

    // --- HTTP behavior against a wiremock server ---

    /// Found by the admin panel's end-to-end check: a blocked user's routes
    /// were sent with bare links, so the router stored them under keys no
    /// request reads and kept serving the old ones.
    #[tokio::test]
    async fn bulk_upserts_key_each_route_by_its_domain_like_single_upserts() {
        let server = MockServer::start().await;
        let mut variant = sample_route();
        variant.switch = "b".into();
        Mock::given(method("PUT"))
            .and(path("/v1/routes/bulk"))
            .and(wiremock::matchers::body_partial_json(serde_json::json!([
                { "link": "go.acme.com%2Fabc123", "switch": "main" },
                { "link": "go.acme.com%2Fabc123", "switch": "b" },
            ])))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;

        test_client(server.uri()).bulk_upsert("go.acme.com", &[sample_route(), variant]).await.unwrap();
    }

    #[tokio::test]
    async fn test_upsert_route_uses_route_id_endpoint_when_present() {
        let server = MockServer::start().await;
        let mut route = sample_route();
        route.properties.route_id = Some("route-1".to_string());

        Mock::given(method("PUT"))
            .and(path("/v1/routes/route-1"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        client.upsert_route("example.com", &route).await.unwrap();
    }

    #[tokio::test]
    async fn test_upsert_route_falls_back_to_switch_domain_path_endpoint() {
        let server = MockServer::start().await;
        let route = sample_route(); // no route_id set

        Mock::given(method("PUT"))
            .and(path("/v1/routes/main/example.com/abc123"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        client.upsert_route("example.com", &route).await.unwrap();
    }

    #[tokio::test]
    async fn test_upsert_route_errors_on_non_success_status() {
        let server = MockServer::start().await;
        let route = sample_route();

        Mock::given(method("PUT"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let err = client.upsert_route("example.com", &route).await.unwrap_err();
        assert!(err.to_string().contains("500"));
    }

    #[tokio::test]
    async fn test_delete_route_treats_404_as_success() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let result = client.delete_route("example.com", "abc123", "main").await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_delete_route_errors_on_other_failure_status() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let result = client.delete_route("example.com", "abc123", "main").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_get_route_returns_none_on_404() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let result = client.get_route("example.com", "abc123", "main").await.unwrap();
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_get_route_returns_route_on_success() {
        let server = MockServer::start().await;
        let route = sample_route();
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(&route))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let result = client.get_route("example.com", "abc123", "main").await.unwrap();
        assert_eq!(result.unwrap().switch, "main");
    }

    #[tokio::test]
    async fn test_health_check_reflects_response_status() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/public/health"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        assert!(client.health_check().await.unwrap());
    }

    #[tokio::test]
    async fn test_bulk_delete_deletes_each_route() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .respond_with(ResponseTemplate::new(200))
            .expect(2)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let routes = vec![("abc".to_string(), "main".to_string()), ("def".to_string(), "main".to_string())];
        client.bulk_delete("example.com", &routes).await.unwrap();
    }

    #[tokio::test]
    async fn test_set_custom_pages_sends_both_urls_to_the_domain_endpoint() {
        let server = MockServer::start().await;

        Mock::given(method("PUT"))
            .and(path("/v1/domains/example.com/custom-pages"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        client
            .set_custom_pages("example.com", Some("https://example.com/welcome"), None)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_set_custom_pages_errors_on_failure_status() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/v1/domains/example.com/custom-pages"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let err = client.set_custom_pages("example.com", None, None).await.unwrap_err();
        assert!(err.to_string().contains("Click Router API error"));
    }

    #[tokio::test]
    async fn test_clear_custom_pages_deletes_the_domain_endpoint() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/v1/domains/example.com/custom-pages"))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        client.clear_custom_pages("example.com").await.unwrap();
    }

    #[tokio::test]
    async fn test_clear_custom_pages_treats_404_as_success() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        client.clear_custom_pages("example.com").await.unwrap();
    }
}
