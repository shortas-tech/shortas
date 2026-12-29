//! The public API for customers' programs, at `/public/v1`.
//!
//! Its format is a promise: requests and fields can be added, but not removed,
//! renamed or given another meaning. So it has its own types and shares only
//! code with the dashboard's API. Every request is in [`requests`]; the
//! customer guide has to describe each of them, which a test checks. Names
//! follow the dashboard's API: the same words, in snake_case.

mod answer;
mod auth;
mod routes;
mod stats;
mod workspace;

#[cfg(test)]
mod guide_tests;
#[cfg(test)]
mod tests;

use salvo::http::header::{self, HeaderValue};
use salvo::http::Method;
use salvo::prelude::*;

pub use answer::{Answer, Refusal, Reply};
pub use auth::{KeyAuth, KeyContext};

use super::middleware::{refuse_unknown_query, security_headers, AppState, DepotExt, RateLimiter};
use crate::domain::entities::{ApiError, ErrorCode, Result, Route};

pub const BASE: &str = "/public/v1";

/// One request of the public API.
pub struct PublicRequest {
    pub method: &'static str,
    /// Below [`BASE`], such as `/routes/{id}`.
    pub path: &'static str,
    /// The query parameters it knows. Others are refused.
    pub query: &'static [&'static str],
    mount: fn(Router) -> Router,
}

macro_rules! requests {
    ($($verb:ident $name:literal $path:literal [$($query:literal),*] $handler:path;)*) => {
        vec![$(PublicRequest {
            method: $name,
            path: $path,
            query: &[$($query),*],
            mount: |router| router.$verb($handler),
        }),*]
    };
}

/// Every request of the public API.
pub fn requests() -> Vec<PublicRequest> {
    requests![
        get "GET" "/routes" ["search", "status", "page", "page_size"] routes::list;
        post "POST" "/routes" [] routes::create;
        post "POST" "/routes/bulk" [] routes::create_many;
        get "GET" "/routes/{id}" [] routes::read;
        patch "PATCH" "/routes/{id}" [] routes::update;
        delete "DELETE" "/routes/{id}" [] routes::delete;
        get "GET" "/stats/summary" ["from", "to", "route_id"] stats::totals;
        get "GET" "/stats/{breakdown}" ["from", "to", "route_id", "limit"] stats::breakdown;
        get "GET" "/conversions" ["page", "page_size"] workspace::list_conversions;
        get "GET" "/conversions/{id}" [] workspace::read_conversion;
        get "GET" "/conversions/{id}/stats/summary" ["from", "to", "route_id"] stats::conversion;
        get "GET" "/domains" ["page", "page_size"] workspace::list_domains;
        get "GET" "/workspace" [] workspace::read;
    ]
}

/// The public API's routes. They have an allowance of their own, and web pages
/// of any site may call them: only the key gives access, never a cookie.
pub fn public_api_routes(limiter: RateLimiter) -> Router {
    let mut router = Router::with_path(BASE.trim_start_matches('/')).hoop(headers).hoop(KeyAuth).hoop(limiter);
    for request in requests() {
        let path = Router::with_path(request.path.trim_start_matches('/')).hoop(KnownQuery(request.query));
        router = router.push((request.mount)(path));
    }
    router.push(Router::with_path("{**rest}").goal(no_such_request))
}

/// Goes around every other step, so that web pages can read refusals too, and
/// a browser's question before a request (preflight) needs no key.
#[handler]
async fn headers(req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
    if req.method() == Method::OPTIONS {
        let headers = res.headers_mut();
        headers.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST, PATCH, DELETE"));
        headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("Authorization, Content-Type"));
        headers.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("86400"));
        res.status_code(StatusCode::NO_CONTENT);
        ctrl.skip_rest();
    } else {
        ctrl.call_next(req, depot, res).await;
    }
    let headers = res.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    headers.insert(
        header::ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static("Retry-After, X-RateLimit-Limit, X-RateLimit-Remaining"),
    );
    security_headers(res);
}

#[handler]
async fn no_such_request(req: &mut Request) -> Refusal {
    ApiError::new(ErrorCode::NotFound, format!("There is no request {} {}", req.method(), req.uri().path())).into()
}

/// Refuses query parameters the request doesn't know, so that a typing
/// mistake in a filter doesn't silently return everything.
struct KnownQuery(&'static [&'static str]);

#[async_trait]
impl Handler for KnownQuery {
    async fn handle(&self, req: &mut Request, _depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
        if let Err(e) = refuse_unknown_query(req, self.0) {
            Refusal::from(e).render(res);
            ctrl.skip_rest();
        }
    }
}

/// Who is calling, and the services to answer with.
struct Call<'a> {
    key: &'a KeyContext,
    app: &'a AppState,
}

impl<'a> Call<'a> {
    fn new(depot: &'a Depot) -> Result<Self> {
        let key = depot.get_typed::<KeyContext>().map_err(|_| ApiError::internal("No key in the request context"))?;
        let app = depot.app_state().map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(Self { key, app })
    }

    /// The route with this ID if it is in the key's workspace. Any other one
    /// is not found, even one the key's creator can open in the dashboard.
    async fn route(&self, id: &str) -> Result<Route> {
        let not_found = || ApiError::not_found("Route", id);
        let uuid = uuid::Uuid::parse_str(id).map_err(|_| not_found())?;
        match self.app.route_service.get(self.key.workspace_id, uuid, &self.key.user_id).await {
            Err(e) if matches!(e.code, ErrorCode::Forbidden | ErrorCode::NotFound) => Err(not_found()),
            other => other,
        }
    }

    /// The route that `route_id` names, if the request has one.
    async fn route_filter(&self, req: &Request) -> Result<Option<Route>> {
        match req.query::<String>("route_id") {
            Some(id) => Ok(Some(self.route(&id).await?)),
            None => Ok(None),
        }
    }
}

fn id(req: &Request) -> String {
    req.param("id").unwrap_or_default()
}

/// A whole number in the query, within `1..=max`.
fn number(req: &Request, name: &str, default: i32, max: i32) -> Result<i32> {
    let Some(value) = req.query::<String>(name) else { return Ok(default) };
    match value.parse::<i32>() {
        Ok(n) if (1..=max).contains(&n) => Ok(n),
        _ if max == i32::MAX => Err(ApiError::validation(format!("Invalid {name} '{value}': use a number from 1"))),
        _ => Err(ApiError::validation(format!("Invalid {name} '{value}': use a number from 1 to {max}"))),
    }
}
