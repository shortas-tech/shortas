//! The public API for customers' programs, at `/public/v1`.
//!
//! Its format is a promise: requests and fields can be added, but not removed,
//! renamed or given another meaning. So it has its own types and shares only
//! code with the dashboard's API. Every request is in [`requests`]; the
//! customer guide has to describe each of them, which a test checks. Names
//! follow the dashboard's API: the same words, in camel case.

mod answer;
mod auth;
mod routes;
mod stats;
mod workspace;

#[cfg(test)]
mod guide_tests;
#[cfg(test)]
mod tests;

use salvo::prelude::*;

pub use answer::{Answer, Refusal, Reply};
pub use auth::{KeyAuth, KeyContext};

use super::middleware::{security_headers, AppState, DepotExt, RateLimiter};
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
        get "GET" "/routes" ["search", "status", "page", "pageSize"] routes::list;
        post "POST" "/routes" [] routes::create;
        post "POST" "/routes/bulk" [] routes::create_many;
        get "GET" "/routes/{id}" [] routes::read;
        patch "PATCH" "/routes/{id}" [] routes::update;
        delete "DELETE" "/routes/{id}" [] routes::delete;
        get "GET" "/stats/summary" ["from", "to", "routeId"] stats::totals;
        get "GET" "/stats/{breakdown}" ["from", "to", "routeId", "limit"] stats::breakdown;
        get "GET" "/conversions" ["page", "pageSize"] workspace::list_conversions;
        get "GET" "/conversions/{id}" [] workspace::read_conversion;
        get "GET" "/conversions/{id}/stats/summary" ["from", "to", "routeId"] stats::conversion;
        get "GET" "/domains" ["page", "pageSize"] workspace::list_domains;
        get "GET" "/workspace" [] workspace::read;
    ]
}

/// The public API's routes. They have an allowance of their own, and send no
/// permission for browsers from other sites (CORS): keys belong on servers.
pub fn public_api_routes(limiter: RateLimiter) -> Router {
    let mut router = Router::with_path(BASE.trim_start_matches('/')).hoop(headers).hoop(KeyAuth).hoop(limiter);
    for request in requests() {
        let path = Router::with_path(request.path.trim_start_matches('/')).hoop(KnownQuery(request.query));
        router = router.push((request.mount)(path));
    }
    router.push(Router::with_path("{**rest}").goal(no_such_request))
}

#[handler]
async fn headers(req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
    ctrl.call_next(req, depot, res).await;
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
        if let Some(unknown) = req.queries().keys().find(|name| !self.0.contains(&name.as_str())) {
            let known = if self.0.is_empty() { "none".to_string() } else { self.0.join(", ") };
            let message = format!("Unknown parameter '{unknown}'. Known here: {known}");
            Refusal::from(ApiError::validation(message)).render(res);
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
        let route = match self.app.route_service.get_by_id(uuid, &self.key.user_id).await {
            Err(e) if matches!(e.code, ErrorCode::Forbidden | ErrorCode::NotFound) => return Err(not_found()),
            other => other?,
        };
        let workspace = route.properties.workspace_id.as_deref().and_then(|w| uuid::Uuid::parse_str(w).ok());
        if workspace == Some(self.key.workspace_id) { Ok(route) } else { Err(not_found()) }
    }

    /// The route that `routeId` names, if the request has one.
    async fn route_filter(&self, req: &Request) -> Result<Option<Route>> {
        match req.query::<String>("routeId") {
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
