//! JWT authentication middleware for Keycloak and Cognito.

use async_trait::async_trait;
use jsonwebtoken::{decode, decode_header, jwk::JwkSet, DecodingKey, Validation};
use reqwest::Client;
use salvo::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{debug, error, warn};

use super::{render_error, DepotExt};
use crate::domain::entities::{ApiError, UserProfile, API_KEY_PREFIX};
use crate::settings::{IdentityProvider, JwtSettings};

/// How often to re-upsert a seen user into the local directory table.
const USER_DIRECTORY_TTL: Duration = Duration::from_secs(600);

/// How long a Cognito userinfo answer is reused for the same user.
const USERINFO_TTL: Duration = Duration::from_secs(600);

/// Most users whose userinfo is kept at once.
const USERINFO_CACHE_MAX: usize = 10_000;

/// JWT claims from Keycloak or Cognito. Each provider fills only some.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub email: Option<String>,
    pub name: Option<String>,
    pub preferred_username: Option<String>,
    pub email_verified: Option<bool>,
    pub realm_access: Option<RealmAccess>,
    pub resource_access: Option<serde_json::Value>,
    pub exp: i64,
    pub iat: i64,
    pub iss: String,
    /// Keycloak only: Cognito access tokens have no audience.
    #[serde(default)]
    pub aud: Option<serde_json::Value>,
    /// Cognito: `access` or `id`.
    #[serde(default)]
    pub token_use: Option<String>,
    /// Cognito: the app client the access token was issued to.
    #[serde(default)]
    pub client_id: Option<String>,
    /// Cognito: the user's username.
    #[serde(default)]
    pub username: Option<String>,
    /// Cognito: the groups the user belongs to.
    #[serde(default, rename = "cognito:groups")]
    pub cognito_groups: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealmAccess {
    pub roles: Vec<String>,
}

impl JwtClaims {
    /// The user these claims describe. Roles come from where the provider
    /// puts them, and from nowhere else.
    fn into_profile(self, provider: IdentityProvider) -> UserProfile {
        let (roles, preferred_username) = match provider {
            IdentityProvider::Keycloak => {
                (self.realm_access.map(|ra| ra.roles).unwrap_or_default(), self.preferred_username)
            }
            IdentityProvider::Cognito => (self.cognito_groups.unwrap_or_default(), self.username),
        };
        UserProfile {
            id: self.sub,
            email: self.email,
            name: self.name,
            preferred_username,
            email_verified: self.email_verified.unwrap_or(false),
            roles,
        }
    }
}

/// What Cognito's userinfo endpoint says about the user.
#[derive(Debug, Clone, Default, Deserialize)]
struct UserInfo {
    email: Option<String>,
    name: Option<String>,
    /// Cognito sends `"true"`/`"false"` as strings.
    #[serde(default)]
    email_verified: Option<serde_json::Value>,
}

impl UserInfo {
    fn email_verified(&self) -> bool {
        match &self.email_verified {
            Some(serde_json::Value::Bool(b)) => *b,
            Some(serde_json::Value::String(s)) => s == "true",
            _ => false,
        }
    }
}

/// JWKS cache with automatic refresh.
struct JwksCache {
    jwks: JwkSet,
    fetched_at: Instant,
    ttl: Duration,
}

impl JwksCache {
    fn is_expired(&self) -> bool {
        self.fetched_at.elapsed() > self.ttl
    }
}

/// JWT authentication handler. Clones share the JWKS and userinfo caches.
#[derive(Clone)]
pub struct JwtAuth {
    settings: JwtSettings,
    http_client: Client,
    jwks_cache: Arc<RwLock<Option<JwksCache>>>,
    user_seen_cache: Arc<RwLock<HashMap<String, Instant>>>,
    userinfo_cache: Arc<RwLock<HashMap<String, (Instant, UserInfo)>>>,
}

impl JwtAuth {
    /// Create a new JWT authentication handler.
    pub fn new(settings: JwtSettings) -> Self {
        Self {
            settings,
            http_client: Client::new(),
            jwks_cache: Arc::new(RwLock::new(None)),
            user_seen_cache: Arc::new(RwLock::new(HashMap::new())),
            userinfo_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// A handler that trusts the given key set instead of fetching
    /// `jwks_url`, so tests can sign their own tokens.
    #[cfg(test)]
    pub fn with_static_jwks(settings: JwtSettings, jwks: JwkSet) -> Self {
        let auth = Self::new(settings);
        *auth.jwks_cache.try_write().expect("new cache is unlocked") = Some(JwksCache {
            jwks,
            fetched_at: Instant::now(),
            ttl: Duration::from_secs(24 * 3600),
        });
        auth
    }

    /// Opportunistically upsert the authenticated user into the local user
    /// directory (used for invite search), throttled so it's not a DB write
    /// on every single request.
    async fn touch_user_directory(&self, depot: &Depot, profile: &UserProfile) {
        let Some(email) = profile.email.as_deref() else {
            return;
        };

        {
            let cache = self.user_seen_cache.read().await;
            if let Some(seen_at) = cache.get(&profile.id) {
                if seen_at.elapsed() < USER_DIRECTORY_TTL {
                    return;
                }
            }
        }

        if let Ok(app_state) = depot.app_state() {
            let user_repo = app_state.user_repo.clone();
            if let Err(e) = user_repo.upsert(&profile.id, email, profile.name.as_deref(), profile.is_admin()).await {
                warn!("Failed to upsert user directory entry for {}: {}", profile.id, e);
                return;
            }
        }

        let mut cache = self.user_seen_cache.write().await;
        cache.insert(profile.id.clone(), Instant::now());
    }

    /// Fetch JWKS from Keycloak.
    async fn fetch_jwks(&self) -> anyhow::Result<JwkSet> {
        let response = self
            .http_client
            .get(&self.settings.jwks_url)
            .timeout(Duration::from_secs(10))
            .send()
            .await?;

        let jwks: JwkSet = response.json().await?;
        Ok(jwks)
    }

    /// Get JWKS with caching.
    async fn get_jwks(&self) -> anyhow::Result<JwkSet> {
        // Check cache first
        {
            let cache = self.jwks_cache.read().await;
            if let Some(ref cached) = *cache {
                if !cached.is_expired() {
                    return Ok(cached.jwks.clone());
                }
            }
        }

        // Fetch fresh JWKS
        let jwks = self.fetch_jwks().await?;

        // Update cache
        {
            let mut cache = self.jwks_cache.write().await;
            *cache = Some(JwksCache {
                jwks: jwks.clone(),
                fetched_at: Instant::now(),
                ttl: Duration::from_secs(300), // 5 minutes
            });
        }

        Ok(jwks)
    }

    /// Check the token's signature, expiry and issuer, then what the
    /// provider says makes it one of ours: the audience on Keycloak; on
    /// Cognito, an access token issued to one of the allowed app clients.
    async fn validate_token(&self, token: &str) -> anyhow::Result<JwtClaims> {
        let header = decode_header(token)?;
        let kid = header
            .kid
            .ok_or_else(|| anyhow::anyhow!("Token missing kid"))?;

        let jwks = self.get_jwks().await?;
        let jwk = jwks
            .find(&kid)
            .ok_or_else(|| anyhow::anyhow!("Key not found in JWKS"))?;
        let decoding_key = DecodingKey::from_jwk(jwk)?;

        let mut validation = Validation::new(header.alg);
        validation.set_issuer(&[&self.settings.issuer]);
        match self.settings.provider {
            IdentityProvider::Keycloak => {
                validation.set_audience(&[&self.settings.audience]);
                // The audience is only compared if present, unless required here.
                validation.set_required_spec_claims(&["exp", "iss", "aud"]);
            }
            IdentityProvider::Cognito => validation.validate_aud = false,
        }
        let claims = decode::<JwtClaims>(token, &decoding_key, &validation)?.claims;

        if self.settings.provider == IdentityProvider::Cognito {
            // ID tokens carry the client as `aud` and are not for APIs.
            if claims.token_use.as_deref() != Some("access") {
                anyhow::bail!("Not a Cognito access token");
            }
            let client = claims.client_id.as_deref().unwrap_or_default();
            if !self.settings.allowed_client_ids().contains(&client) {
                anyhow::bail!("Token issued to an app client that is not allowed: {client}");
            }
        }
        Ok(claims)
    }

    /// The user a valid token stands for. Cognito access tokens carry no
    /// email or name, so those come from the user pool's userinfo endpoint.
    async fn authenticate(&self, token: &str) -> anyhow::Result<UserProfile> {
        let claims = self.validate_token(token).await?;
        let mut profile = claims.into_profile(self.settings.provider);
        if self.settings.provider == IdentityProvider::Cognito && profile.email.is_none() {
            if let Some(info) = self.userinfo(&profile.id, token).await {
                profile.email_verified = info.email_verified();
                profile.email = info.email;
                profile.name = profile.name.or(info.name);
            }
        }
        Ok(profile)
    }

    /// The user's userinfo, cached per user. `None` when it can't be had:
    /// the request then goes on without an email, as a Keycloak token
    /// without one does.
    async fn userinfo(&self, sub: &str, token: &str) -> Option<UserInfo> {
        {
            let cache = self.userinfo_cache.read().await;
            if let Some((at, info)) = cache.get(sub) {
                if at.elapsed() < USERINFO_TTL {
                    return Some(info.clone());
                }
            }
        }

        let response = self
            .http_client
            .get(&self.settings.userinfo_url)
            .bearer_auth(token)
            .timeout(Duration::from_secs(5))
            .send()
            .await;
        let info = match response {
            Ok(r) if r.status().is_success() => match r.json::<UserInfo>().await {
                Ok(info) => info,
                Err(e) => {
                    warn!("Unreadable userinfo for {}: {}", sub, e);
                    return None;
                }
            },
            Ok(r) => {
                warn!("Userinfo for {} answered {}", sub, r.status());
                return None;
            }
            Err(e) => {
                warn!("Userinfo for {} failed: {}", sub, e);
                return None;
            }
        };

        let mut cache = self.userinfo_cache.write().await;
        if cache.len() >= USERINFO_CACHE_MAX {
            cache.retain(|_, (at, _)| at.elapsed() < USERINFO_TTL);
            if cache.len() >= USERINFO_CACHE_MAX {
                cache.clear();
            }
        }
        cache.insert(sub.to_string(), (Instant::now(), info.clone()));
        Some(info)
    }
}

/// The one request a blocked user may still make: reading their own profile,
/// which says they are blocked, so the dashboard can tell them.
pub const SUSPENDED_USER_PATH: &str = "/api/v1/user/me";

/// Whether a system admin blocked the caller and this request is refused.
/// Covers the MCP server too, which goes through this middleware.
async fn is_suspended(req: &Request, depot: &Depot, profile: &UserProfile) -> bool {
    if req.method() == salvo::http::Method::GET && req.uri().path() == SUSPENDED_USER_PATH {
        return false;
    }
    match depot.app_state() {
        Ok(state) => state.blocked_users.is_blocked(&profile.id).await,
        Err(_) => false,
    }
}

/// Accepting the Terms, which has to be possible before they are accepted.
const ACCEPT_TERMS_PATH: &str = "/api/v1/user/terms-acceptance";

/// The admin panel's requests. They need the administrator role, and don't
/// depend on the administrator's own acceptance.
const ADMIN_PATH: &str = "/api/v1/admin";

/// The refusal if the caller still has to accept the current Terms. Covers
/// the MCP server too, like `is_suspended`.
async fn terms_refusal(req: &Request, depot: &Depot, profile: &UserProfile) -> Option<ApiError> {
    use salvo::http::Method;
    let path = req.uri().path();
    let exempt = (req.method() == Method::GET && path == SUSPENDED_USER_PATH)
        || (req.method() == Method::POST && path == ACCEPT_TERMS_PATH)
        || path.strip_prefix(ADMIN_PATH).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    if exempt {
        return None;
    }
    let state = depot.app_state().ok()?;
    let required = state.terms.is_required(&profile.id).await;
    required.then(|| ApiError::terms_not_accepted(&state.settings.email.dashboard_base_url))
}

#[async_trait]
impl Handler for JwtAuth {
    async fn handle(
        &self,
        req: &mut Request,
        depot: &mut Depot,
        res: &mut Response,
        ctrl: &mut FlowCtrl,
    ) {
        // Skip authentication for OPTIONS requests (CORS preflight)
        if req.method() == salvo::http::Method::OPTIONS {
            ctrl.call_next(req, depot, res).await;
            return;
        }

        // Extract token from Authorization header
        let auth_header = req.headers().get("Authorization");

        let token = match auth_header {
            Some(value) => {
                let value_str = value.to_str().unwrap_or("");
                if value_str.starts_with("Bearer ") {
                    &value_str[7..]
                } else {
                    warn!("Invalid Authorization header format");
                    res.status_code(StatusCode::UNAUTHORIZED);
                    res.render(Json(serde_json::json!({
                        "code": "UNAUTHORIZED",
                        "message": "Invalid Authorization header format"
                    })));
                    ctrl.skip_rest();
                    return;
                }
            }
            None => {
                debug!("Missing Authorization header");
                res.status_code(StatusCode::UNAUTHORIZED);
                res.render(Json(serde_json::json!({
                    "code": "UNAUTHORIZED",
                    "message": "Authorization header required"
                })));
                ctrl.skip_rest();
                return;
            }
        };

        // Keys never work here. Say so where a developer would try them first.
        if token.starts_with(API_KEY_PREFIX) {
            let message = if req.uri().path().starts_with("/api/v1") {
                "API keys only work in the public API, at /public/v1"
            } else {
                "Invalid or expired token"
            };
            render_error(res, ApiError::unauthorized(message));
            ctrl.skip_rest();
            return;
        }

        // Validate token
        match self.authenticate(token).await {
            Ok(user_profile) => {
                debug!("Authenticated user: {}", user_profile.id);
                self.touch_user_directory(depot, &user_profile).await;
                if is_suspended(req, depot, &user_profile).await {
                    render_error(res, ApiError::account_suspended());
                    ctrl.skip_rest();
                    return;
                }
                if let Some(refusal) = terms_refusal(req, depot, &user_profile).await {
                    render_error(res, refusal);
                    ctrl.skip_rest();
                    return;
                }
                depot.insert_typed(user_profile);
                ctrl.call_next(req, depot, res).await;
            }
            Err(e) => {
                error!("Token validation failed: {}", e);
                res.status_code(StatusCode::UNAUTHORIZED);
                res.render(Json(serde_json::json!({
                    "code": "UNAUTHORIZED",
                    "message": "Invalid or expired token"
                })));
                ctrl.skip_rest();
            }
        }
    }
}

/// Extension trait for getting user profile from depot.
pub trait UserExt {
    fn user_profile(&self) -> anyhow::Result<&UserProfile>;
    fn user_id(&self) -> anyhow::Result<String>;
    fn user_email(&self) -> anyhow::Result<String>;
}

impl UserExt for Depot {
    fn user_profile(&self) -> anyhow::Result<&UserProfile> {
        self.get_typed::<UserProfile>()
            .map_err(|_| anyhow::anyhow!("User profile not found in depot"))
    }

    fn user_id(&self) -> anyhow::Result<String> {
        Ok(self.user_profile()?.id.clone())
    }

    fn user_email(&self) -> anyhow::Result<String> {
        self.user_profile()?
            .email
            .clone()
            .ok_or_else(|| anyhow::anyhow!("User email not found"))
    }
}

#[cfg(test)]
mod tests {
    use salvo::test::{ResponseExt, TestClient};
    use serde_json::{json, Value};
    use wiremock::MockServer;

    use crate::presentation::controllers::{in_workspace_controller, user_controller};
    use crate::presentation::mcp::test_support::{jwt_auth, sign, token, AUDIENCE, ISSUER};
    use crate::presentation::mcp::test_world::{World, ME};
    use crate::presentation::middleware::AppStateMiddleware;
    use salvo::prelude::*;

    /// Stands in for controllers that these tests don't need.
    #[handler]
    async fn reached(res: &mut Response) {
        res.render(Json(json!({ "reached": true })));
    }

    async fn api(world: &World, server: &MockServer) -> Service {
        let state = world.app_state(server).await;
        Service::new(
            Router::with_path("api/v1")
                .hoop(AppStateMiddleware::new(state))
                .hoop(jwt_auth())
                .push(user_controller())
                .push(in_workspace_controller())
                .push(Router::with_path("admin").get(reached).push(Router::with_path("users").get(reached)))
                .push(Router::with_path("administrator").get(reached)),
        )
    }

    fn routes_url(world: &World) -> String {
        format!("http://localhost/api/v1/workspaces/{}/routes", world.team.id)
    }

    async fn send(service: &Service, req: salvo::test::RequestBuilder) -> (u16, Value) {
        let mut res = req.bearer_auth(token(ME, AUDIENCE, 300)).send(service).await;
        (res.status_code.unwrap().as_u16(), res.take_json().await.unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn a_blocked_user_can_only_read_their_own_profile() {
        let world = World { blocked: true, ..World::default() };
        let server = MockServer::start().await;
        let service = api(&world, &server).await;

        let (status, body) = send(&service, TestClient::get("http://localhost/api/v1/user/me")).await;
        assert_eq!(status, 200);
        assert_eq!(body["is_blocked"], true);

        let create = TestClient::post(routes_url(&world))
            .json(&json!({ "dest": "https://me.test/x", "domain_id": world.my_domain.id }));
        for (what, req) in [
            ("list routes", TestClient::get(routes_url(&world))),
            ("create a route", create),
            ("initialize", TestClient::post("http://localhost/api/v1/user/initialize")),
        ] {
            let (status, body) = send(&service, req).await;
            assert_eq!(status, 403, "{what}");
            assert_eq!(body["code"], "ACCOUNT_SUSPENDED", "{what}: {body}");
        }
        assert!(world.saved.lock().unwrap().is_empty(), "no route was created");
    }

    const ME_URL: &str = "http://localhost/api/v1/user/me";
    const ACCEPT_URL: &str = "http://localhost/api/v1/user/terms-acceptance";

    fn routes(world: &World) -> salvo::test::RequestBuilder {
        TestClient::get(routes_url(world))
    }

    #[tokio::test]
    async fn a_user_can_do_nothing_else_until_they_accept_the_terms() {
        let world = World { terms: Some("2027-01-15"), ..World::default() };
        let server = MockServer::start().await;
        let service = api(&world, &server).await;

        let (status, body) = send(&service, TestClient::get(ME_URL)).await;
        assert_eq!(status, 200);
        assert_eq!(body["terms"], json!({ "version": "2027-01-15", "required": true, "previously_accepted": false }));

        let create = TestClient::post(routes_url(&world))
            .json(&json!({ "dest": "https://me.test/x", "domain_id": world.my_domain.id }));
        for (what, req) in [
            ("list routes", routes(&world)),
            ("create a route", create),
            ("initialize", TestClient::post("http://localhost/api/v1/user/initialize")),
            ("a path like the administration's", TestClient::get("http://localhost/api/v1/administrator")),
        ] {
            let (status, body) = send(&service, req).await;
            assert_eq!(status, 403, "{what}");
            assert_eq!(body["code"], "TERMS_NOT_ACCEPTED", "{what}: {body}");
        }
        assert!(world.saved.lock().unwrap().is_empty(), "no route was created");

        let (status, body) = send(&service, TestClient::post(ACCEPT_URL).json(&json!({ "version": "2026-01-01" }))).await;
        assert_eq!((status, &body["code"]), (409, &json!("CONFLICT")), "an outdated version");
        assert_eq!(send(&service, routes(&world)).await.0, 403);

        for _ in 0..2 {
            let (status, _) = send(&service, TestClient::post(ACCEPT_URL).json(&json!({ "version": "2027-01-15" }))).await;
            assert_eq!(status, 204);
        }
        assert_ne!(send(&service, routes(&world)).await.0, 403, "accepting counts at once");
        assert_eq!(send(&service, TestClient::get(ME_URL)).await.1["terms"]["required"], false);
    }

    #[tokio::test]
    async fn the_administration_does_not_depend_on_accepted_terms() {
        let world = World { terms: Some("2027-01-15"), ..World::default() };
        let server = MockServer::start().await;
        let service = api(&world, &server).await;
        for path in ["admin", "admin/users"] {
            let (status, body) = send(&service, TestClient::get(format!("http://localhost/api/v1/{path}"))).await;
            assert_eq!((status, &body["reached"]), (200, &json!(true)), "{path}");
        }
    }

    #[tokio::test]
    async fn a_blocked_user_is_told_about_the_block_and_can_not_accept() {
        let world = World { terms: Some("2027-01-15"), blocked: true, ..World::default() };
        let server = MockServer::start().await;
        let service = api(&world, &server).await;
        for req in [routes(&world), TestClient::post(ACCEPT_URL).json(&json!({ "version": "2027-01-15" }))] {
            let (status, body) = send(&service, req).await;
            assert_eq!((status, &body["code"]), (403, &json!("ACCOUNT_SUSPENDED")));
        }
    }

    #[tokio::test]
    async fn without_terms_nothing_is_said_about_them() {
        let world = World::default();
        let server = MockServer::start().await;
        let service = api(&world, &server).await;
        assert_eq!(send(&service, TestClient::get(ME_URL)).await.1.get("terms"), None);
        assert_ne!(send(&service, routes(&world)).await.0, 403);
    }

    #[tokio::test]
    async fn other_users_are_let_through_and_not_marked_blocked() {
        let world = World::default();
        let server = MockServer::start().await;
        let service = api(&world, &server).await;
        let (status, body) = send(&service, TestClient::get("http://localhost/api/v1/user/me")).await;
        assert_eq!(status, 200);
        assert_eq!(body["is_blocked"], false);
    }

    #[tokio::test]
    async fn keycloak_tokens_that_are_not_ours_are_refused() {
        let now = chrono::Utc::now().timestamp();
        let ours = json!({ "sub": ME, "iss": ISSUER, "aud": AUDIENCE, "iat": now, "exp": now + 300 });
        let auth = jwt_auth();
        assert!(auth.authenticate(&sign(ours.clone())).await.is_ok());

        for claim in ["aud", "iss", "exp"] {
            let mut claims = ours.clone();
            claims.as_object_mut().unwrap().remove(claim);
            assert!(auth.authenticate(&sign(claims)).await.is_err(), "a token without {claim} was accepted");
        }

        for (what, claim, value) in [
            ("another audience", "aud", json!("account")),
            ("an unreadable audience", "aud", json!(7)),
            ("another issuer", "iss", json!("http://localhost:8080/realms/other")),
            ("an unreadable issuer", "iss", json!({ "x": ISSUER })),
            ("an expired token", "exp", json!(now - 300)),
            ("an unreadable expiry", "exp", json!("never")),
        ] {
            let mut claims = ours.clone();
            claims[claim] = value;
            assert!(auth.authenticate(&sign(claims)).await.is_err(), "{what} was accepted");
        }
    }

    mod cognito {
        use super::super::JwtAuth;
        use crate::presentation::mcp::test_support::{jwt_auth_with, sign};
        use crate::presentation::mcp::test_world::{World, ME};
        use crate::presentation::controllers::user_controller;
        use crate::presentation::middleware::AppStateMiddleware;
        use crate::settings::{IdentityProvider, JwtSettings};
        use salvo::prelude::*;
        use salvo::test::{ResponseExt, TestClient};
        use serde_json::{json, Value};
        use wiremock::matchers::{header, method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        const ISSUER: &str = "https://cognito-idp.eu-west-1.amazonaws.com/eu-west-1_test";
        const DASHBOARD: &str = "dashboard-client";
        const USERINFO: &str = "/oauth2/userInfo";

        fn auth(server: &MockServer) -> JwtAuth {
            jwt_auth_with(JwtSettings {
                issuer: ISSUER.into(),
                audience: String::new(),
                jwks_url: "http://unused.invalid/jwks".into(),
                provider: IdentityProvider::Cognito,
                allowed_clients: format!("{DASHBOARD}, admin-client"),
                userinfo_url: format!("{}{USERINFO}", server.uri()),
            })
        }

        /// A Cognito access token for `sub` from the dashboard client, with
        /// `changes` applied (a `null` removes the claim).
        fn token(sub: &str, changes: Value) -> String {
            let now = chrono::Utc::now().timestamp();
            let mut claims = json!({
                "sub": sub, "iss": ISSUER, "token_use": "access", "client_id": DASHBOARD,
                "username": sub, "scope": "openid email profile", "iat": now, "exp": now + 300,
            });
            for (k, v) in changes.as_object().unwrap() {
                if v.is_null() {
                    claims.as_object_mut().unwrap().remove(k);
                } else {
                    claims[k] = v.clone();
                }
            }
            sign(claims)
        }

        async fn userinfo(server: &MockServer, email: &str, times: u64) {
            Mock::given(method("GET"))
                .and(path(USERINFO))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "sub": "ignored", "email": email, "email_verified": "true", "name": "Ana Lima",
                })))
                .expect(times)
                .mount(server)
                .await;
        }

        #[tokio::test]
        async fn a_dashboard_access_token_is_accepted_with_the_email_from_userinfo() {
            let server = MockServer::start().await;
            let t = token("ana", json!({}));
            Mock::given(method("GET"))
                .and(path(USERINFO))
                .and(header("authorization", format!("Bearer {t}").as_str()))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "email": "ana@example.com", "email_verified": "true", "name": "Ana Lima",
                })))
                .expect(1)
                .mount(&server)
                .await;

            let profile = auth(&server).authenticate(&t).await.unwrap();
            assert_eq!(profile.id, "ana");
            assert_eq!(profile.email.as_deref(), Some("ana@example.com"));
            assert_eq!(profile.name.as_deref(), Some("Ana Lima"));
            assert_eq!(profile.preferred_username.as_deref(), Some("ana"));
            assert!(profile.email_verified);
            assert!(!profile.is_admin());
        }

        #[tokio::test]
        async fn tokens_that_are_not_ours_are_refused() {
            let server = MockServer::start().await;
            userinfo(&server, "x@example.com", 0).await;
            let auth = auth(&server);
            let now = chrono::Utc::now().timestamp();
            for (what, t) in [
                ("an ID token", token("ana", json!({"token_use": "id", "aud": DASHBOARD}))),
                ("no token_use", token("ana", json!({"token_use": null}))),
                ("another app client", token("ana", json!({"client_id": "someone-else"}))),
                ("no app client", token("ana", json!({"client_id": null}))),
                ("another issuer", token("ana", json!({"iss": "https://cognito-idp.eu-west-1.amazonaws.com/other"}))),
                ("an expired token", token("ana", json!({"iat": now - 900, "exp": now - 300}))),
            ] {
                assert!(auth.authenticate(&t).await.is_err(), "{what} was accepted");
            }
        }

        #[tokio::test]
        async fn the_admin_group_makes_a_system_administrator() {
            let server = MockServer::start().await;
            userinfo(&server, "root@example.com", 2).await;
            let auth = auth(&server);
            let admin = auth.authenticate(&token("root", json!({"cognito:groups": ["admin"]}))).await.unwrap();
            assert!(admin.is_admin());
            let user = auth.authenticate(&token("joe", json!({"cognito:groups": ["user"]}))).await.unwrap();
            assert!(!user.is_admin());
        }

        #[tokio::test]
        async fn realm_roles_mean_nothing_on_cognito() {
            let server = MockServer::start().await;
            userinfo(&server, "eve@example.com", 1).await;
            let t = token("eve", json!({"realm_access": {"roles": ["admin"]}}));
            assert!(!auth(&server).authenticate(&t).await.unwrap().is_admin());
        }

        #[tokio::test]
        async fn userinfo_is_asked_once_per_user_while_cached() {
            let server = MockServer::start().await;
            userinfo(&server, "ana@example.com", 1).await;
            let auth = auth(&server);
            for _ in 0..2 {
                let profile = auth.authenticate(&token("ana", json!({}))).await.unwrap();
                assert_eq!(profile.email.as_deref(), Some("ana@example.com"));
            }
        }

        #[tokio::test]
        async fn a_userinfo_failure_still_authenticates_without_an_email() {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path(USERINFO))
                .respond_with(ResponseTemplate::new(503))
                .mount(&server)
                .await;
            let profile = auth(&server).authenticate(&token("ana", json!({}))).await.unwrap();
            assert_eq!(profile.id, "ana");
            assert!(profile.email.is_none());
        }

        #[tokio::test]
        async fn the_user_directory_gets_the_email_and_admin_flag() {
            let world = World::default();
            let server = MockServer::start().await;
            userinfo(&server, "me@example.com", 1).await;
            let state = world.app_state(&server).await;
            let service = Service::new(
                Router::with_path("api/v1")
                    .hoop(AppStateMiddleware::new(state))
                    .hoop(auth(&server))
                    .push(user_controller()),
            );
            let mut res = TestClient::get("http://localhost/api/v1/user/me")
                .bearer_auth(token(ME, json!({"cognito:groups": ["admin"]})))
                .send(&service)
                .await;
            assert_eq!(res.status_code.unwrap().as_u16(), 200);
            // Controllers read the email from the profile, as on Keycloak.
            let body: Value = res.take_json().await.unwrap();
            assert_eq!(body["email"], "me@example.com", "{body}");
            let directory = world.directory.lock().unwrap().clone();
            assert_eq!(directory, [(ME.to_string(), "me@example.com".to_string(), Some("Ana Lima".to_string()), true)]);
        }
    }
}
