//! Health check endpoints.

use std::{future::Future, time::Duration};

use salvo::prelude::*;
use serde::Serialize;

use crate::presentation::middleware::DepotExt;

/// Health status response.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthStatus {
    pub status: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub database: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elasticsearch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub click_router: Option<String>,
}

/// Longest that one dependency gets to answer.
const CHECK_TIMEOUT: Duration = Duration::from_secs(3);

/// `ok`, or `error` when the check fails, says no or takes too long.
async fn state_of<E>(check: impl Future<Output = Result<bool, E>>) -> &'static str {
    match tokio::time::timeout(CHECK_TIMEOUT, check).await {
        Ok(Ok(true)) => "ok",
        _ => "error",
    }
}

/// Basic health check.
#[endpoint(
    operation_id = "health_check",
    summary = "Health check",
    description = "Basic health check endpoint",
    tags("Health"),
    responses(
        (status_code = 200, description = "Service is healthy", body = HealthStatus)
    )
)]
pub async fn health_check(res: &mut Response) {
    res.render(Json(HealthStatus {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        database: None,
        elasticsearch: None,
        storage: None,
        click_router: None,
    }));
}

/// State of what this service needs. For people and alerts: load balancers
/// ask `/health/ready` instead, because every copy shares these.
#[endpoint(
    operation_id = "dependencies_check",
    summary = "Dependencies check",
    description = "Check the services that the API depends on",
    tags("Health"),
    responses(
        (status_code = 200, description = "All dependencies answer", body = HealthStatus),
        (status_code = 503, description = "At least one dependency doesn't answer", body = HealthStatus)
    )
)]
pub async fn dependencies_check(depot: &mut Depot, res: &mut Response) {
    let Ok(state) = depot.app_state() else {
        res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
        return;
    };
    let (database, elasticsearch, storage, click_router) = tokio::join!(
        state_of(async { state.plan_repo.list().await.map(|_| true) }),
        state_of(state.search_service.health_check()),
        state_of(state.storage_service.health_check()),
        state_of(state.click_router.health_check()),
    );
    let all_ok = [database, elasticsearch, storage, click_router].iter().all(|state| *state == "ok");

    res.status_code(if all_ok { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE });
    res.render(Json(HealthStatus {
        status: if all_ok { "ok" } else { "degraded" }.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        database: Some(database.to_string()),
        elasticsearch: Some(elasticsearch.to_string()),
        storage: Some(storage.to_string()),
        click_router: Some(click_router.to_string()),
    }));
}

/// Liveness check (basic process check).
#[endpoint(
    operation_id = "liveness_check",
    summary = "Liveness check",
    description = "Check if service process is alive",
    tags("Health"),
    responses(
        (status_code = 200, description = "Service is alive", body = HealthStatus)
    )
)]
pub async fn liveness_check(res: &mut Response) {
    res.render(Json(HealthStatus {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        database: None,
        elasticsearch: None,
        storage: None,
        click_router: None,
    }));
}
