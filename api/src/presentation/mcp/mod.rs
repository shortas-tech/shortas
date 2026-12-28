//! Remote MCP server at `/mcp` (Streamable HTTP, stateless) and its OAuth
//! protected-resource metadata (RFC 9728).
//!
//! `/mcp` sits behind the same `JwtAuth` and `RateLimiter` as `/api/v1`; the
//! rate limiter is shared, so dashboard and MCP traffic draw on one per-user
//! budget. Only `/mcp` adds the `WWW-Authenticate` challenge MCP clients use to
//! discover where to sign in.

pub mod errors;
mod server;
pub mod telemetry;
pub mod tools;

#[cfg(test)]
mod read_tool_tests;
#[cfg(test)]
mod write_tool_tests;
#[cfg(test)]
pub(crate) mod test_world;

use std::sync::Arc;

use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use salvo::http::header::{self, HeaderValue};
use salvo::http::StatusCode;
use salvo::prelude::*;

pub use server::{ShortasMcp, ToolCtx};

use super::middleware::{AppState, JwtAuth, RateLimiter, UserExt};
use crate::settings::McpSettings;

const METADATA_PATH: &str = ".well-known/oauth-protected-resource";

/// Everything the MCP routes need from the API's settings and shared hoops.
pub struct McpMount {
    pub settings: McpSettings,
    /// Keycloak realm issuer, advertised as the authorization server.
    pub issuer: String,
    pub jwt_auth: JwtAuth,
    pub rate_limiter: RateLimiter,
}

/// The MCP routes, or an empty router when MCP is disabled (so `/mcp` is 404).
pub fn mcp_routes(mount: McpMount) -> Router {
    if !mount.settings.enabled {
        return Router::new();
    }
    let urls = ResourceUrls::new(&mount.settings.resource_url);
    let mut body = serde_json::json!({
        "resource": mount.settings.resource_url,
        "authorization_servers": [mount.issuer],
        "bearer_methods_supported": ["header"],
        "resource_name": "Shortas",
    });
    if !mount.settings.scopes.is_empty() {
        body["scopes_supported"] = serde_json::json!(mount.settings.scopes);
    }
    let metadata = ProtectedResourceMetadata { body };
    Router::new()
        .push(Router::with_path(METADATA_PATH).get(metadata.clone()))
        // RFC 9728 §3.1 location for a resource with a path (`/mcp`).
        .push(Router::with_path(format!("{METADATA_PATH}/{}", urls.path_suffix)).get(metadata))
        .push(mcp_route(&mount.settings, &urls, mount.jwt_auth, mount.rate_limiter))
}

/// URLs derived from the configured resource URL.
struct ResourceUrls {
    /// `WWW-Authenticate` header value for 401 responses.
    challenge: HeaderValue,
    /// The resource path without its leading slash, e.g. `mcp`.
    path_suffix: String,
}

impl ResourceUrls {
    fn new(resource_url: &str) -> Self {
        let (origin, path) = match url::Url::parse(resource_url) {
            Ok(url) => (url.origin().ascii_serialization(), url.path().trim_matches('/').to_string()),
            Err(_) => (String::new(), "mcp".to_string()),
        };
        let challenge = format!("Bearer resource_metadata=\"{origin}/{METADATA_PATH}\"");
        Self {
            challenge: HeaderValue::from_str(&challenge).unwrap_or_else(|_| HeaderValue::from_static("Bearer")),
            path_suffix: if path.is_empty() { "mcp".to_string() } else { path },
        }
    }
}

#[derive(Clone)]
struct ProtectedResourceMetadata {
    body: serde_json::Value,
}

#[async_trait]
impl Handler for ProtectedResourceMetadata {
    async fn handle(&self, _req: &mut Request, _depot: &mut Depot, res: &mut Response, _ctrl: &mut FlowCtrl) {
        res.render(Json(self.body.clone()));
    }
}

/// Adds the RFC 9728 challenge to 401 responses from the hoops below it.
struct Challenge(HeaderValue);

#[async_trait]
impl Handler for Challenge {
    async fn handle(&self, req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
        ctrl.call_next(req, depot, res).await;
        if res.status_code == Some(StatusCode::UNAUTHORIZED) {
            res.headers_mut().insert(header::WWW_AUTHENTICATE, self.0.clone());
        }
    }
}

/// Moves the authenticated user and the app state from the depot into the
/// request extensions, which salvo hands to the tower service and rmcp exposes
/// to tools (see [`ToolCtx`]).
#[handler]
async fn tool_context(req: &mut Request, depot: &mut Depot) {
    if let Ok(user) = depot.user_profile() {
        let user = user.clone();
        req.extensions_mut().insert(user);
    }
    if let Ok(app) = depot.get_typed::<AppState>() {
        let app = app.clone();
        req.extensions_mut().insert(app);
    }
}

fn mcp_route(settings: &McpSettings, urls: &ResourceUrls, jwt_auth: JwtAuth, rate_limiter: RateLimiter) -> Router {
    let mut config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true);
    let hosts = settings.effective_allowed_hosts();
    // An empty list would disable the Host check, so keep rmcp's loopback default instead.
    if !hosts.is_empty() {
        config = config.with_allowed_hosts(hosts);
    }
    let service = StreamableHttpService::new(|| Ok(ShortasMcp), Arc::new(NeverSessionManager::default()), config);
    Router::with_path(urls.path_suffix.clone())
        .hoop(Challenge(urls.challenge.clone()))
        .hoop(jwt_auth)
        .hoop(rate_limiter)
        .hoop(tool_context)
        .goal(TowerServiceCompat::<salvo::http::ReqBody, _, _, _>::compat(service))
}

#[cfg(test)]
pub(crate) mod test_support {
    use jsonwebtoken::jwk::{AlgorithmParameters, CommonParameters, Jwk, JwkSet, OctetKeyParameters, OctetKeyType};
    use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
    use base64::Engine;

    use crate::presentation::middleware::JwtAuth;
    use crate::settings::JwtSettings;

    pub const ISSUER: &str = "http://localhost:8080/realms/test";
    pub const AUDIENCE: &str = "shortas-api";
    const SECRET: &[u8] = b"mcp-test-secret-mcp-test-secret!";

    pub fn jwt_auth() -> JwtAuth {
        jwt_auth_with(JwtSettings {
            issuer: ISSUER.into(),
            audience: AUDIENCE.into(),
            jwks_url: "http://unused.invalid/certs".into(),
            ..Default::default()
        })
    }

    /// A handler with `settings` that trusts the test key.
    pub fn jwt_auth_with(settings: JwtSettings) -> JwtAuth {
        let jwk = Jwk {
            common: CommonParameters { key_id: Some("test".into()), ..Default::default() },
            algorithm: AlgorithmParameters::OctetKey(OctetKeyParameters {
                key_type: OctetKeyType::Octet,
                value: base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(SECRET),
            }),
        };
        JwtAuth::with_static_jwks(settings, JwkSet { keys: vec![jwk] })
    }

    /// A token for `sub`, signed with the test key; `exp_in` seconds from now.
    pub fn token(sub: &str, audience: &str, exp_in: i64) -> String {
        let now = chrono::Utc::now().timestamp();
        sign(serde_json::json!({
            "sub": sub, "email": format!("{sub}@example.com"),
            "iss": ISSUER, "aud": audience, "iat": now, "exp": now + exp_in,
        }))
    }

    /// `claims`, signed with the test key.
    pub fn sign(claims: serde_json::Value) -> String {
        let mut header = Header::new(Algorithm::HS256);
        header.kid = Some("test".into());
        encode(&header, &claims, &EncodingKey::from_secret(SECRET).unwrap()).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use salvo::test::{ResponseExt, TestClient};
    use serde_json::{json, Value};

    use super::test_support::{jwt_auth, token, AUDIENCE, ISSUER};
    use super::*;
    use crate::presentation::middleware::RateLimitConfig;

    const RESOURCE: &str = "http://localhost/mcp";
    const METADATA_URL: &str = "http://localhost/.well-known/oauth-protected-resource";

    fn settings(enabled: bool) -> McpSettings {
        McpSettings { enabled, resource_url: RESOURCE.into(), ..Default::default() }
    }

    fn service_with(settings: McpSettings, rate_limiter: RateLimiter) -> Service {
        Service::new(mcp_routes(McpMount { settings, issuer: ISSUER.into(), jwt_auth: jwt_auth(), rate_limiter }))
    }

    fn service(enabled: bool) -> Service {
        service_with(settings(enabled), RateLimiter::new())
    }

    fn initialize(bearer: Option<&str>) -> salvo::test::RequestBuilder {
        let mut req = TestClient::post("http://localhost/mcp")
            .add_header("accept", "application/json, text/event-stream", true)
            .json(&json!({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1" },
                },
            }));
        if let Some(bearer) = bearer {
            req = req.bearer_auth(bearer);
        }
        req
    }

    #[tokio::test]
    async fn disabled_serves_nothing() {
        let service = service(false);
        let res = initialize(Some(&token("u", AUDIENCE, 300))).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::NOT_FOUND));
        let res = TestClient::get(METADATA_URL).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::NOT_FOUND));
    }

    #[tokio::test]
    async fn initialize_with_a_valid_token_advertises_tools() {
        let mut res = initialize(Some(&token("u", AUDIENCE, 300))).send(&service(true)).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        let body: Value = res.take_json().await.unwrap();
        assert!(body["result"]["capabilities"]["tools"].is_object(), "{body}");
        assert_eq!(body["result"]["serverInfo"]["name"], "shortas");
    }

    #[tokio::test]
    async fn unauthenticated_requests_are_challenged() {
        let service = service(true);
        let expired = token("u", AUDIENCE, -3600);
        let wrong_audience = token("u", "someone-else", 300);
        for (case, bearer) in [("missing", None), ("expired", Some(expired.as_str())), ("wrong audience", Some(wrong_audience.as_str()))] {
            let res = initialize(bearer).send(&service).await;
            assert_eq!(res.status_code, Some(StatusCode::UNAUTHORIZED), "{case}");
            assert_eq!(
                res.headers().get(header::WWW_AUTHENTICATE).and_then(|v| v.to_str().ok()),
                Some(format!("Bearer resource_metadata=\"{METADATA_URL}\"").as_str()),
                "{case}"
            );
        }
    }

    #[tokio::test]
    async fn rest_401_has_no_challenge() {
        let jwt = crate::settings::JwtSettings::default();
        let service = Service::new(crate::presentation::controllers::api_routes(jwt, settings(true), false));
        let res = TestClient::get(format!("http://localhost/api/v1/workspaces/{}/routes", uuid::Uuid::nil())).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::UNAUTHORIZED));
        assert!(res.headers().get(header::WWW_AUTHENTICATE).is_none());

        let res = initialize(None).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::UNAUTHORIZED));
        assert!(res.headers().get(header::WWW_AUTHENTICATE).is_some(), "mounted by api_routes");
    }

    #[tokio::test]
    async fn over_the_rate_limit_gets_429() {
        let limiter = RateLimiter::with_config(RateLimitConfig { max_requests: 1, window_seconds: 3600, burst: 1 });
        let service = service_with(settings(true), limiter);
        let bearer = token("busy", AUDIENCE, 300);
        assert_eq!(initialize(Some(&bearer)).send(&service).await.status_code, Some(StatusCode::OK));
        assert_eq!(initialize(Some(&bearer)).send(&service).await.status_code, Some(StatusCode::TOO_MANY_REQUESTS));
        // Buckets are per user.
        let other = token("calm", AUDIENCE, 300);
        assert_eq!(initialize(Some(&other)).send(&service).await.status_code, Some(StatusCode::OK));
    }

    #[tokio::test]
    async fn protected_resource_metadata() {
        let service = service(true);
        for url in [METADATA_URL.to_string(), format!("{METADATA_URL}/mcp")] {
            let mut res = TestClient::get(&url).send(&service).await;
            assert_eq!(res.status_code, Some(StatusCode::OK), "{url}");
            let body: Value = res.take_json().await.unwrap();
            assert_eq!(body["resource"], RESOURCE);
            assert_eq!(body["authorization_servers"], json!([ISSUER]));
            assert_eq!(body["bearer_methods_supported"], json!(["header"]));
        }
    }

    #[tokio::test]
    async fn other_hosts_are_refused() {
        let res = initialize(Some(&token("u", AUDIENCE, 300)))
            .add_header("host", "evil.example", true)
            .send(&service(true))
            .await;
        assert_eq!(res.status_code, Some(StatusCode::FORBIDDEN));
    }
}
