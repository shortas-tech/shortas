use chrono::{Duration, Utc};
use salvo::oapi::endpoint;
use salvo::prelude::*;
use std::sync::Arc;
use tracing::{error, info};

use crate::adapters::api::app_state::AppState;
use crate::adapters::rabbitmq::messages::RouteStatusChangedMessage;
use crate::dto::{
    CreateRouteRequest, ErrorResponse, PaginationInfo, RouteDto, RouteListResponse,
};
use crate::model::RouteToVerify;

pub fn api_routes() -> Router {
    Router::with_path("/routes")
        .get(list_routes)
        .post(create_route)
        .push(Router::with_path("/{id}").get(get_route).delete(delete_route))
        .push(Router::with_path("/{id}/verify").post(trigger_verification))
}

#[endpoint(
    operation_id = "list_routes",
    summary = "List all routes for verification",
    description = "Retrieves a list of all routes registered for safety verification.",
    parameters(
        ("page" = u32, Query, description = "Page number (default: 1)"),
        ("pageSize" = u32, Query, description = "Number of items per page (default: 20)"),
        ("ownerId" = String, Query, description = "Filter by owner ID")
    ),
    responses(
        (status_code = 200, description = "List of routes retrieved successfully", body = RouteListResponse),
        (status_code = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn list_routes(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let page: u32 = req.query::<u32>("page").unwrap_or(1).max(1);
    let page_size: u32 = req.query::<u32>("pageSize").unwrap_or(20).min(100);
    let owner_id = req.query::<String>("ownerId");

    let app_state = depot.get_typed::<Arc<AppState>>().unwrap();

    match app_state
        .route_store
        .list_routes(owner_id.as_deref(), page, page_size)
        .await
    {
        Ok((routes, total_count)) => {
            let total_pages = (total_count as f64 / page_size as f64).ceil() as u64;
            let response = RouteListResponse {
                data: routes.into_iter().map(RouteDto::from).collect(),
                pagination: PaginationInfo {
                    page,
                    page_size,
                    total_count,
                    total_pages,
                },
            };
            res.render(Json(response));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ErrorResponse::internal(&e.to_string())));
        }
    }
}

#[endpoint(
    operation_id = "create_route",
    summary = "Register a route for verification",
    description = "Registers a new route for safety verification. Uses upsert - updates if exists.",
    responses(
        (status_code = 201, description = "Route registered successfully", body = RouteDto),
        (status_code = 400, description = "Invalid request", body = ErrorResponse),
        (status_code = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn create_route(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let create_req: CreateRouteRequest = match req.parse_json().await {
        Ok(r) => r,
        Err(e) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render(Json(ErrorResponse::validation("body", &e.to_string())));
            return;
        }
    };

    if create_req.id.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render(Json(ErrorResponse::validation("id", "Route ID is required")));
        return;
    }

    if create_req.link.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render(Json(ErrorResponse::validation("link", "Link is required")));
        return;
    }

    if create_req.destinations.is_empty() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render(Json(ErrorResponse::validation("destinations", "At least one destination is required")));
        return;
    }

    let app_state = depot.get_typed::<Arc<AppState>>().unwrap();

    // Convert request to RouteToVerify (upsert will handle create or update)
    let route: RouteToVerify = create_req.into();

    match app_state.route_store.store_route(&route).await {
        Ok(_) => {
            info!("Route registered for verification: {} with {} destinations",
                  route.link, route.destinations.len());
            res.status_code(StatusCode::CREATED);
            res.render(Json(RouteDto::from(route)));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ErrorResponse::internal(&e.to_string())));
        }
    }
}

#[endpoint(
    operation_id = "get_route",
    summary = "Get route by ID",
    description = "Retrieves a route by its ID.",
    parameters(
        ("id" = String, Path, description = "Route ID")
    ),
    responses(
        (status_code = 200, description = "Route found", body = RouteDto),
        (status_code = 404, description = "Route not found", body = ErrorResponse),
        (status_code = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn get_route(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();

    let app_state = depot.get_typed::<Arc<AppState>>().unwrap();

    match app_state.route_store.get_route(&id).await {
        Ok(Some(route)) => {
            res.render(Json(RouteDto::from(route)));
        }
        Ok(None) => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json(ErrorResponse::not_found("Route", &id)));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ErrorResponse::internal(&e.to_string())));
        }
    }
}

#[endpoint(
    operation_id = "delete_route",
    summary = "Remove route from verification",
    description = "Removes a route from safety verification.",
    parameters(
        ("id" = String, Path, description = "Route ID")
    ),
    responses(
        (status_code = 200, description = "Route removed successfully"),
        (status_code = 404, description = "Route not found", body = ErrorResponse),
        (status_code = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn delete_route(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();

    let app_state = depot.get_typed::<Arc<AppState>>().unwrap();

    // Check if route exists
    match app_state.route_store.get_route(&id).await {
        Ok(Some(_)) => {}
        Ok(None) => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json(ErrorResponse::not_found("Route", &id)));
            return;
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ErrorResponse::internal(&e.to_string())));
            return;
        }
    }

    match app_state.route_store.delete_route(&id).await {
        Ok(_) => {
            info!("Route removed from verification: {}", id);
            res.status_code(StatusCode::OK);
            res.render(Json(serde_json::json!({
                "message": "Route removed from verification",
                "id": id
            })));
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ErrorResponse::internal(&e.to_string())));
        }
    }
}

#[endpoint(
    operation_id = "trigger_verification",
    summary = "Trigger immediate verification",
    description = "Triggers an immediate safety verification for a route.",
    parameters(
        ("id" = String, Path, description = "Route ID")
    ),
    responses(
        (status_code = 200, description = "Verification completed", body = RouteDto),
        (status_code = 404, description = "Route not found", body = ErrorResponse),
        (status_code = 500, description = "Internal server error", body = ErrorResponse),
        (status_code = 503, description = "The check couldn't be completed", body = ErrorResponse)
    )
)]
pub async fn trigger_verification(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();

    let app_state = depot.get_typed::<Arc<AppState>>().unwrap();

    // Get route
    let route = match app_state.route_store.get_route(&id).await {
        Ok(Some(r)) => r,
        Ok(None) => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json(ErrorResponse::not_found("Route", &id)));
            return;
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ErrorResponse::internal(&e.to_string())));
            return;
        }
    };

    // Check destinations against Safe Browsing
    if route.destinations.is_empty() {
        // No destinations to check
        res.render(Json(RouteDto::from(route)));
        return;
    }

    if let Err(e) = app_state.safe_browsing_client.confirm_ready().await {
        res.status_code(StatusCode::SERVICE_UNAVAILABLE);
        res.render(Json(ErrorResponse::unavailable(&format!("Safe Browsing isn't ready: {:#}", e))));
        return;
    }
    let result = match app_state.safe_browsing_client.check_urls(&route.destinations).await {
        Ok(r) => r,
        Err(e) => {
            res.status_code(StatusCode::SERVICE_UNAVAILABLE);
            res.render(Json(ErrorResponse::unavailable(&format!("The check is incomplete: {:#}", e))));
            return;
        }
    };

    let now = Utc::now();
    let next_check = now + Duration::hours(if result.is_safe() { 24 } else { 1 });
    let message = RouteStatusChangedMessage::new(&route, &result, now, next_check);

    if let Some(reason) = &message.blocked_reason {
        info!("Route {} flagged as unsafe: {} - blocking", id, reason);
        if let Err(e) = app_state.route_store.update_route_status(&id, "Blocked", Some(reason)).await {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(ErrorResponse::internal(&e.to_string())));
            return;
        }
    }
    if let Err(e) = app_state.publish(&message).await {
        // The Management API doesn't know the result, so the worker makes the check again.
        if let Err(e) = app_state.route_store.postpone_safety_check(&id, now).await {
            error!("Failed to schedule another check of route {}: {}", id, e);
        }
        res.status_code(StatusCode::SERVICE_UNAVAILABLE);
        res.render(Json(ErrorResponse::unavailable(&format!("The result couldn't be published: {:#}", e))));
        return;
    }
    if let Err(e) = app_state.route_store.update_safety_check_timestamps(&id, now, next_check).await {
        res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
        res.render(Json(ErrorResponse::internal(&e.to_string())));
        return;
    }
    info!("Route {} verification complete (safe: {})", id, result.is_safe());

    // Get updated route
    match app_state.route_store.get_route(&id).await {
        Ok(Some(updated)) => res.render(Json(RouteDto::from(updated))),
        _ => res.render(Json(RouteDto::from(route))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::safe_browsing::SafeBrowsingClient;
    use crate::settings::SafeBrowsingSettings;
    use crate::test_support::{MemoryRouteStore, Outage, RecordingPublisher, SafeBrowsingMock};
    use salvo::test::{ResponseExt, TestClient};

    struct InjectState(Arc<AppState>);

    #[async_trait]
    impl Handler for InjectState {
        async fn handle(&self, _req: &mut Request, depot: &mut Depot, _res: &mut Response, _ctrl: &mut FlowCtrl) {
            depot.insert_typed(self.0.clone());
        }
    }

    async fn verify(
        store: &MemoryRouteStore,
        safe_browsing: &SafeBrowsingMock,
        publisher: &RecordingPublisher,
    ) -> (StatusCode, serde_json::Value) {
        let client = SafeBrowsingClient::new(&SafeBrowsingSettings {
            base_url: safe_browsing.uri(),
            timeout_seconds: 5,
            self_test_url: SafeBrowsingMock::TEST_URL.to_string(),
        });
        let state = Arc::new(AppState::new(Box::new(store.clone()), Some(Arc::new(publisher.clone())), client));
        let service = Service::new(Router::new().hoop(InjectState(state)).push(api_routes()));
        let mut res = TestClient::post("http://localhost/routes/r/verify").send(&service).await;
        (res.status_code.unwrap(), res.take_json().await.unwrap())
    }

    #[tokio::test]
    async fn verify_reports_safe_and_unsafe_routes() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        safe_browsing.flag("https://bad.example.com").await;
        let publisher = RecordingPublisher::default();

        let safe = MemoryRouteStore::with(&[("r", &["https://good.example.com"])]);
        let (status, body) = verify(&safe, &safe_browsing, &publisher).await;
        assert_eq!((status, &body["status"]), (StatusCode::OK, &"Active".into()));
        assert!(safe.get("r").last_safety_check.is_some());

        let bad = MemoryRouteStore::with(&[("r", &["https://bad.example.com"])]);
        let (status, body) = verify(&bad, &safe_browsing, &publisher).await;
        assert_eq!((status, &body["status"]), (StatusCode::OK, &"Blocked".into()));
        assert_eq!(publisher.sent(), [("r".into(), "Safe".into(), 0), ("r".into(), "Blocked".into(), 1)]);
    }

    #[tokio::test]
    async fn verify_is_unavailable_when_the_check_cannot_be_completed() {
        let not_ready = SafeBrowsingMock::without_lists().await;
        let failing = SafeBrowsingMock::ready().await;
        failing.fail("https://example.com").await;

        for safe_browsing in [not_ready, failing] {
            let store = MemoryRouteStore::with(&[("r", &["https://example.com"])]);
            let publisher = RecordingPublisher::default();
            let (status, _) = verify(&store, &safe_browsing, &publisher).await;
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(store.get("r").last_safety_check, None);
            assert!(publisher.sent().is_empty());
        }
    }

    #[tokio::test]
    async fn a_result_that_cannot_be_published_leaves_the_route_due() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        let store = MemoryRouteStore::with(&[("r", &["https://good.example.com"])]);
        let publisher = RecordingPublisher::default();
        publisher.set(Outage::Unnoticed);

        let (status, _) = verify(&store, &safe_browsing, &publisher).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        let route = store.get("r");
        assert_eq!(route.last_safety_check, None);
        assert!(route.next_safety_check.unwrap() <= Utc::now().timestamp_millis());
    }
}
