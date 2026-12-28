//! API controllers for all endpoints.

pub mod admin;
pub mod admin_tenants;
pub mod api_keys;
pub mod billing;
pub mod certificates;
pub mod clickstream;
pub mod conversions;
pub mod domains;
pub mod health;
pub mod invitations;
pub mod notifications;
pub mod plan_admin;
pub mod plans;
pub mod routes;
pub mod user;
pub mod users;
pub mod workspaces;

pub use api_keys::*;
pub use billing::*;
pub use certificates::*;
pub use clickstream::*;
pub use conversions::*;
pub use domains::*;
pub use health::*;
pub use invitations::*;
pub use notifications::*;
pub use plan_admin::*;
pub use plans::*;
pub use routes::*;
pub use user::*;
pub use users::*;
pub use workspaces::*;

use salvo::http::header::{self, HeaderValue};
use salvo::http::StatusCode;
use salvo::prelude::*;

use super::middleware::{DescribedQuery, JwtAuth, RateLimiter, SecurityHeaders};
use crate::settings::{JwtSettings, McpSettings};

/// CORS preflight handler for OPTIONS requests.
#[handler]
pub async fn cors_preflight(res: &mut Response) {
    res.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    res.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST, PUT, DELETE, PATCH, OPTIONS, HEAD"));
    res.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("Authorization, Content-Type, Accept, Origin, X-Requested-With"));
    res.headers_mut().insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("86400"));
    res.status_code(StatusCode::NO_CONTENT);
}

/// Add OPTIONS handler to a router for all paths.
fn with_options(router: Router) -> Router {
    router.options(cors_preflight)
}

/// Build all API routes. The billing routes exist only when `billing_enabled`.
pub fn api_routes(jwt_settings: JwtSettings, mcp_settings: McpSettings, billing_enabled: bool) -> Router {
    let guards = Guards {
        jwt_auth: JwtAuth::new(jwt_settings.clone()),
        rate_limiter: RateLimiter::new(),
        key_rate_limiter: RateLimiter::new(),
    };
    guarded_routes(guards, jwt_settings.issuer, mcp_settings, billing_enabled)
}

/// What checks requests before they reach a handler.
pub(crate) struct Guards {
    pub jwt_auth: JwtAuth,
    /// For signed-in users, in the dashboard and through MCP.
    pub rate_limiter: RateLimiter,
    /// For requests with API keys, so that a busy script doesn't lock its
    /// creator out of the dashboard.
    pub key_rate_limiter: RateLimiter,
}

pub(crate) fn guarded_routes(guards: Guards, issuer: String, mcp_settings: McpSettings, billing_enabled: bool) -> Router {
    let Guards { jwt_auth, rate_limiter, key_rate_limiter } = guards;

    // Public routes (no auth required)
    let public_routes = Router::new()
        .push(with_options(Router::with_path("health").get(health::health_check)))
        .push(with_options(Router::with_path("health/ready").get(health::readiness_check)))
        .push(with_options(Router::with_path("health/live").get(health::liveness_check)))
        // Public API routes (no auth required) - matches C# [AllowAnonymous]
        .push(with_options(Router::with_path("api/v1/domains/shared").get(domains::list_shared_domains)))
        // Public invitation preview, used by the unauthenticated email-link landing page.
        .push(Router::with_path("api/v1").push(invitations::invitations_public_controller()));
    // Polar's webhook: signature-checked, outside JWT auth and the per-user rate limit.
    let public_routes = if billing_enabled {
        public_routes.push(Router::with_path("api/v1").push(billing::billing_webhook_controller()))
    } else {
        public_routes
    };

    // Protected routes (auth required) - mounted at /api/v1
    let protected_routes = Router::with_path("api/v1")
        .hoop(jwt_auth.clone())
        .hoop(rate_limiter.clone())
        .push(routes::routes_controller())
        .push(domains::domains_controller())
        .push(workspaces::workspaces_controller())
        .push(Router::with_path("workspaces/{id}").push(invitations::workspace_invitations_controller()))
        .push(Router::with_path("workspaces/{id}").push(conversions::conversions_controller()))
        .push(Router::with_path("workspaces/{id}").push(api_keys::api_keys_controller()))
        .push(plans::plans_controller())
        .push(plan_admin::plan_admin_controller())
        .push(admin::admin_controller())
        .push(invitations::invitations_controller())
        .push(users::users_controller())
        .push(notifications::notifications_controller())
        .push(certificates::certificates_controller())
        .push(clickstream::clickstream_controller())
        .push(clickstream::stats_controller())
        .push(user::user_controller());
    let protected_routes =
        if billing_enabled { protected_routes.push(billing::billing_controller()) } else { protected_routes };
    let described = DescribedQuery::of(&protected_routes);
    let protected_routes = protected_routes.hoop(described);

    // Remote MCP server: same JWT auth and the same rate-limit buckets as /api/v1.
    let mcp_routes = super::mcp::mcp_routes(super::mcp::McpMount {
        settings: mcp_settings,
        issuer,
        jwt_auth: jwt_auth.clone(),
        rate_limiter: rate_limiter.clone(),
    });

    let own_sites = Router::new()
        .hoop(SecurityHeaders)
        .push(public_routes)
        .push(mcp_routes)
        .push(protected_routes);
    Router::new().push(super::public_api::public_api_routes(key_rate_limiter)).push(own_sites)
}

#[cfg(test)]
mod tests {
    use super::*;
    use salvo::test::TestClient;

    async fn status(service: &Service, path: &str) -> u16 {
        TestClient::post(format!("http://localhost{path}")).send(service).await.status_code.unwrap().as_u16()
    }

    const BILLING_PATHS: [&str; 3] = ["/api/v1/billing/polar/webhook", "/api/v1/billing/checkout", "/api/v1/billing/portal"];

    #[tokio::test]
    async fn billing_routes_are_absent_when_billing_is_off() {
        let service = Service::new(api_routes(JwtSettings::default(), McpSettings::default(), false));
        for path in BILLING_PATHS {
            assert_eq!(status(&service, path).await, 404, "{path}");
        }
    }

    #[tokio::test]
    async fn billing_routes_exist_when_billing_is_on() {
        let service = Service::new(api_routes(JwtSettings::default(), McpSettings::default(), true));
        for path in BILLING_PATHS {
            assert_ne!(status(&service, path).await, 404, "{path}");
        }
        // Checkout and portal need a signed-in user; the webhook does not.
        assert_eq!(status(&service, "/api/v1/billing/checkout").await, 401);
        assert_eq!(status(&service, "/api/v1/billing/portal").await, 401);
    }

    #[tokio::test]
    async fn openapi_lists_billing_endpoints_only_when_enabled() {
        let doc = |billing| {
            let router = api_routes(JwtSettings::default(), McpSettings::default(), billing);
            salvo::oapi::OpenApi::new("t", "1").merge_router(&router).to_json().unwrap()
        };
        let on = doc(true);
        for path in BILLING_PATHS {
            assert!(on.contains(&format!("\"{path}\"")), "{path} missing");
        }
        for op in ["create_checkout", "create_portal_session", "polar_webhook"] {
            assert!(on.contains(op), "{op} missing");
        }
        assert!(!doc(false).contains("/api/v1/billing"));
    }

    /// Every name in the API's description is in snake_case: query parameters
    /// and fields of requests and answers.
    #[tokio::test]
    async fn names_are_in_snake_case() {
        let router = api_routes(JwtSettings::default(), McpSettings::default(), true);
        let doc = serde_json::to_value(salvo::oapi::OpenApi::new("t", "1").merge_router(&router)).unwrap();
        let mut wrong = Vec::new();
        let mut check = |name: &str, place: String| {
            if name.chars().any(|c| c.is_ascii_uppercase() || c == '-') {
                wrong.push(format!("{name} in {place}"));
            }
        };
        for (path, methods) in doc["paths"].as_object().unwrap() {
            for (method, request) in methods.as_object().unwrap() {
                for parameter in request["parameters"].as_array().into_iter().flatten() {
                    check(parameter["name"].as_str().unwrap(), format!("{method} {path}"));
                }
            }
        }
        fn fields(schema: &serde_json::Value, place: &str, check: &mut impl FnMut(&str, String)) {
            match schema {
                serde_json::Value::Object(map) => {
                    for (key, value) in map {
                        // Its keys are field names, one of which can be "properties" too.
                        if let (serde_json::Value::Object(named), "properties") = (value, key.as_str()) {
                            for (name, field) in named {
                                check(name, place.to_string());
                                fields(field, place, check);
                            }
                        } else {
                            fields(value, place, check);
                        }
                    }
                }
                serde_json::Value::Array(items) => items.iter().for_each(|v| fields(v, place, check)),
                _ => {}
            }
        }
        for (name, schema) in doc["components"]["schemas"].as_object().unwrap() {
            fields(schema, name, &mut check);
        }
        assert!(wrong.is_empty(), "{} names are not in snake_case:\n{}", wrong.len(), wrong.join("\n"));
    }

    /// Route owners cannot unblock routes: only system admins can.
    #[tokio::test]
    async fn owner_unblock_is_gone() {
        let router = api_routes(JwtSettings::default(), McpSettings::default(), false);
        let doc = salvo::oapi::OpenApi::new("t", "1").merge_router(&router).to_json().unwrap();
        let doc: serde_json::Value = serde_json::from_str(&doc).unwrap();
        let unblocks: Vec<&String> = doc["paths"].as_object().unwrap().keys().filter(|p| p.ends_with("/unblock")).collect();
        assert!(unblocks.iter().all(|p| p.starts_with("/api/v1/admin/")), "owner unblock still documented: {unblocks:?}");
        assert!(unblocks.iter().any(|p| p.starts_with("/api/v1/admin/routes/")), "admin unblock missing");
        let service = Service::new(router);
        let id = uuid::Uuid::new_v4();
        assert_eq!(status(&service, &format!("/api/v1/routes/{id}/unblock")).await, 404);
        assert_eq!(status(&service, &format!("/api/v1/admin/routes/{id}/unblock")).await, 401, "admins only, behind auth");
    }
}
