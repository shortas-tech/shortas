//! Polar REST client (merchant of record for paid plans). Polar has no Rust
//! SDK; these are the three calls billing needs.

use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde::Deserialize;
use serde_json::json;
use tracing::{info, warn};

use crate::domain::entities::{ApiError, Result};
use crate::domain::traits::{BillingProvider, ProviderSubscription};
use crate::settings::PolarSettings;

/// The API version requests are written against.
const POLAR_VERSION: &str = "2026-10";
const PAGE_SIZE: u32 = 100;
/// How much of an error body goes to the log.
const LOGGED_BODY_LIMIT: usize = 2000;

pub struct PolarClient {
    client: Client,
    base_url: String,
    access_token: String,
    success_url: String,
    /// Where the customer portal's back link leads.
    portal_return_url: String,
}

#[derive(Deserialize)]
struct UrlResponse {
    url: String,
}

#[derive(Deserialize)]
struct PortalResponse {
    customer_portal_url: String,
}

#[derive(Deserialize)]
struct Page {
    items: Vec<PolarSubscription>,
    pagination: Pagination,
}

#[derive(Deserialize)]
struct Pagination {
    max_page: u32,
}

#[derive(Deserialize)]
struct PolarSubscription {
    id: String,
    status: String,
    customer_id: String,
    product_id: String,
    started_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    current_period_end: Option<DateTime<Utc>>,
    #[serde(default)]
    cancel_at_period_end: bool,
}

/// The plan card on the page a checkout returns to. `billing=return` makes the
/// dashboard re-read the subscription, which may have changed in the portal.
fn portal_return_url(success_url: &str) -> String {
    let page = success_url.split(['?', '#']).next().unwrap_or_default();
    format!("{page}?billing=return#plan")
}

impl PolarClient {
    pub fn new(settings: &PolarSettings) -> anyhow::Result<Self> {
        Ok(Self {
            client: Client::builder().timeout(Duration::from_secs(10)).build()?,
            base_url: settings.api_url.trim_end_matches('/').to_string(),
            access_token: settings.access_token.clone(),
            success_url: settings.success_url.clone(),
            portal_return_url: portal_return_url(&settings.success_url),
        })
    }

    fn request(&self, builder: RequestBuilder) -> RequestBuilder {
        builder.bearer_auth(&self.access_token).header("Polar-Version", POLAR_VERSION)
    }

    /// The error callers see. Polar's own response (which can echo the
    /// request: emails, user ids) goes only to the log.
    fn failed(what: &str) -> ApiError {
        ApiError::external_service(format!("The payment provider could not complete the {what} request. Please try again later."))
    }

    async fn send_raw(&self, builder: RequestBuilder, what: &str) -> Result<Response> {
        self.request(builder).send().await.map_err(|e| {
            warn!(error = %e.without_url(), "Polar {what} request failed");
            Self::failed(what)
        })
    }

    async fn check(response: Response, what: &str) -> Result<Response> {
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let body = response.text().await.unwrap_or_default();
        let body: String = body.chars().take(LOGGED_BODY_LIMIT).collect();
        warn!(%status, %body, "Polar {what} returned an error");
        Err(Self::failed(what))
    }

    async fn send(&self, builder: RequestBuilder, what: &str) -> Result<Response> {
        Self::check(self.send_raw(builder, what).await?, what).await
    }

    async fn json<T: for<'de> Deserialize<'de>>(response: Response, what: &str) -> Result<T> {
        response.json().await.map_err(|e| {
            warn!(error = %e, "Polar {what} returned an unexpected body");
            Self::failed(what)
        })
    }
}

#[async_trait]
impl BillingProvider for PolarClient {
    async fn create_checkout(&self, product_id: &str, user_id: &str, email: Option<String>) -> Result<String> {
        let mut body = json!({
            "products": [product_id],
            "external_customer_id": user_id,
            "success_url": self.success_url,
        });
        let url = format!("{}/v1/checkouts/", self.base_url);
        // Prefills the checkout's email field; the customer can still change it.
        let mut response = None;
        if let Some(email) = email {
            let mut with_email = body.clone();
            with_email["customer_email"] = json!(email);
            let first = self.send_raw(self.client.post(&url).json(&with_email), "checkout").await?;
            if first.status() == StatusCode::UNPROCESSABLE_ENTITY {
                // Polar refuses some addresses (e.g. a domain with no DNS);
                // the customer can type one at checkout instead.
                info!("Polar refused the checkout with the user's email; retrying without it");
            } else {
                response = Some(first);
            }
        }
        let response = match response {
            Some(response) => response,
            None => {
                body.as_object_mut().map(|b| b.remove("customer_email"));
                self.send_raw(self.client.post(&url).json(&body), "checkout").await?
            }
        };
        let response = Self::check(response, "checkout").await?;
        Ok(Self::json::<UrlResponse>(response, "checkout").await?.url)
    }

    async fn create_portal_session(&self, user_id: &str) -> Result<String> {
        let url = format!("{}/v1/customer-sessions/", self.base_url);
        let body = json!({ "external_customer_id": user_id, "return_url": self.portal_return_url });
        let response = self.send(self.client.post(url).json(&body), "customer session").await?;
        Ok(Self::json::<PortalResponse>(response, "customer session").await?.customer_portal_url)
    }

    async fn list_subscriptions(&self, user_id: &str) -> Result<Vec<ProviderSubscription>> {
        let url = format!("{}/v1/subscriptions/", self.base_url);
        let mut out = Vec::new();
        let mut page = 1;
        loop {
            let query = [("external_customer_id", user_id.to_string()), ("limit", PAGE_SIZE.to_string()), ("page", page.to_string())];
            let response = self.send(self.client.get(&url).query(&query), "subscriptions").await?;
            let body: Page = Self::json(response, "subscriptions").await?;
            out.extend(body.items.into_iter().map(|s| ProviderSubscription {
                id: s.id,
                status: s.status,
                customer_id: s.customer_id,
                product_id: s.product_id,
                started_at: s.started_at,
                created_at: s.created_at,
                current_period_end: s.current_period_end,
                cancel_at_period_end: s.cancel_at_period_end,
            }));
            if page >= body.pagination.max_page {
                return Ok(out);
            }
            page += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::ErrorCode;
    use wiremock::matchers::{body_partial_json, header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn client(server: &MockServer) -> PolarClient {
        PolarClient::new(&PolarSettings {
            api_url: server.uri(),
            access_token: "polar_oat_test".into(),
            webhook_secret: "whsec_x".into(),
            success_url: "https://app.example.com/settings?checkout={CHECKOUT_ID}".into(),
            products: Default::default(),
        })
        .unwrap()
    }

    fn subscription(id: &str, status: &str) -> serde_json::Value {
        json!({
            "id": id, "status": status, "customer_id": "cus_1", "product_id": "prod_pro",
            "started_at": "2026-11-01T00:00:00Z", "created_at": "2026-11-01T00:00:00Z",
            "current_period_end": "2026-12-01T00:00:00Z", "cancel_at_period_end": false,
            "customer": { "external_id": "user-1" }
        })
    }

    #[tokio::test]
    async fn checkout_sends_product_and_user_and_returns_url() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/checkouts/"))
            .and(header("authorization", "Bearer polar_oat_test"))
            .and(header("polar-version", POLAR_VERSION))
            .and(body_partial_json(json!({
                "products": ["prod_pro"],
                "external_customer_id": "user-1",
                "success_url": "https://app.example.com/settings?checkout={CHECKOUT_ID}",
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "url": "https://polar.test/c/1", "id": "c1" })))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(client(&server).create_checkout("prod_pro", "user-1", None).await.unwrap(), "https://polar.test/c/1");
        let sent: serde_json::Value = server.received_requests().await.unwrap()[0].body_json().unwrap();
        assert!(sent.get("customer_email").is_none(), "no email field without an email");
    }

    #[tokio::test]
    async fn checkout_retries_without_an_email_polar_refuses() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/checkouts/"))
            .and(body_partial_json(json!({ "customer_email": "ann@nowhere.invalid" })))
            .respond_with(ResponseTemplate::new(422).set_body_json(json!({ "error": "RequestValidationError" })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/checkouts/"))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "url": "https://polar.test/c/2" })))
            .mount(&server)
            .await;
        let url = client(&server).create_checkout("prod_pro", "user-1", Some("ann@nowhere.invalid".into())).await.unwrap();
        assert_eq!(url, "https://polar.test/c/2");
        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests.len(), 2);
        let retried: serde_json::Value = requests[1].body_json().unwrap();
        assert!(retried.get("customer_email").is_none());
        assert_eq!(retried["external_customer_id"], "user-1");
    }

    #[tokio::test]
    async fn errors_do_not_expose_polars_response() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/customer-sessions/"))
            .respond_with(ResponseTemplate::new(422).set_body_json(json!({ "detail": [{ "input": "secret@example.com user-1" }] })))
            .mount(&server)
            .await;
        let err = client(&server).create_portal_session("user-1").await.unwrap_err();
        assert!(!err.message.contains("secret@example.com"), "{}", err.message);
        assert!(!err.message.contains("user-1"), "{}", err.message);
        assert!(!err.message.contains("422"), "{}", err.message);
    }

    #[tokio::test]
    async fn checkout_prefills_the_users_email() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/checkouts/"))
            .and(body_partial_json(json!({ "external_customer_id": "user-1", "customer_email": "ann@example.com" })))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "url": "https://polar.test/c/1" })))
            .expect(1)
            .mount(&server)
            .await;
        let url = client(&server).create_checkout("prod_pro", "user-1", Some("ann@example.com".into())).await.unwrap();
        assert_eq!(url, "https://polar.test/c/1");
    }

    #[tokio::test]
    async fn portal_session_returns_portal_url() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/customer-sessions/"))
            .and(body_partial_json(json!({
                "external_customer_id": "user-1",
                "return_url": "https://app.example.com/settings?billing=return#plan"
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "customer_portal_url": "https://polar.test/portal", "token": "t" })))
            .mount(&server)
            .await;
        assert_eq!(client(&server).create_portal_session("user-1").await.unwrap(), "https://polar.test/portal");
    }

    #[tokio::test]
    async fn subscriptions_are_read_across_pages() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/subscriptions/"))
            .and(query_param("external_customer_id", "user-1"))
            .and(query_param("page", "1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [subscription("s1", "active")], "pagination": { "total_count": 2, "max_page": 2 }
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/v1/subscriptions/"))
            .and(query_param("page", "2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [subscription("s0", "canceled")], "pagination": { "total_count": 2, "max_page": 2 }
            })))
            .mount(&server)
            .await;
        let subs = client(&server).list_subscriptions("user-1").await.unwrap();
        assert_eq!(subs.iter().map(|s| (s.id.as_str(), s.status.as_str())).collect::<Vec<_>>(), [("s1", "active"), ("s0", "canceled")]);
        assert_eq!(subs[0].product_id, "prod_pro");
    }

    #[tokio::test]
    async fn no_subscriptions_is_an_empty_list() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/subscriptions/"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [], "pagination": { "total_count": 0, "max_page": 0 } })))
            .mount(&server)
            .await;
        assert!(client(&server).list_subscriptions("user-1").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn client_and_server_errors_are_external_service_errors() {
        for status in [422, 500] {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(status).set_body_string("nope"))
                .mount(&server)
                .await;
            let err = client(&server).create_checkout("prod_pro", "user-1", None).await.unwrap_err();
            assert_eq!(err.code, ErrorCode::ExternalServiceError);
            assert!(!err.message.contains("nope"), "{}", err.message);
        }
    }

    #[tokio::test]
    async fn unreachable_polar_is_an_external_service_error() {
        let server = MockServer::start().await;
        let c = client(&server);
        drop(server);
        assert_eq!(c.list_subscriptions("user-1").await.unwrap_err().code, ErrorCode::ExternalServiceError);
    }
}
