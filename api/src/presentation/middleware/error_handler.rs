//! Error handling middleware and response utilities.

use salvo::prelude::*;
use serde::Serialize;
use tracing::error;

use crate::domain::entities::{ApiError, EntitlementDenial};

/// Standard error response.
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entitlement: Option<EntitlementDenial>,
}

impl From<ApiError> for ErrorResponse {
    fn from(error: ApiError) -> Self {
        Self {
            code: error.code.as_str().to_string(),
            message: error.message,
            details: error.details,
            entitlement: error.entitlement.map(|e| *e),
        }
    }
}

/// Render an API error as JSON response.
pub fn render_error(res: &mut Response, error: ApiError) {
    let status_code = StatusCode::from_u16(error.status_code())
        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

    // Log all errors server-side
    match error.code {
        crate::domain::entities::ErrorCode::InternalError => {
            error!(
                code = %error.code.as_str(),
                message = %error.message,
                details = ?error.details,
                "Internal server error"
            );
        }
        _ => {
            tracing::warn!(
                code = %error.code.as_str(),
                message = %error.message,
                "API error"
            );
        }
    }

    res.status_code(status_code);
    res.render(Json(ErrorResponse::from(error)));
}

/// Render a success response.
pub fn render_success<T: Serialize + Send>(res: &mut Response, data: T) {
    res.status_code(StatusCode::OK);
    res.render(Json(data));
}

/// Render a created response (201).
pub fn render_created<T: Serialize + Send>(res: &mut Response, data: T) {
    res.status_code(StatusCode::CREATED);
    res.render(Json(data));
}

/// Render a no content response (204).
pub fn render_no_content(res: &mut Response) {
    res.status_code(StatusCode::NO_CONTENT);
}

/// Security headers middleware.
pub struct SecurityHeaders;

#[async_trait]
impl Handler for SecurityHeaders {
    async fn handle(
        &self,
        req: &mut Request,
        depot: &mut Depot,
        res: &mut Response,
        ctrl: &mut FlowCtrl,
    ) {
        ctrl.call_next(req, depot, res).await;

        // Add CORS headers
        res.headers_mut().insert(
            "Access-Control-Allow-Origin",
            "*".parse().unwrap(),
        );
        res.headers_mut().insert(
            "Access-Control-Allow-Methods",
            "GET, POST, PUT, DELETE, PATCH, OPTIONS, HEAD".parse().unwrap(),
        );
        res.headers_mut().insert(
            "Access-Control-Allow-Headers",
            "Authorization, Content-Type, Accept, Origin, X-Requested-With".parse().unwrap(),
        );

        security_headers(res);
    }
}

/// Headers for every answer, whoever may read it.
pub fn security_headers(res: &mut Response) {
    res.headers_mut().insert(
        "X-Content-Type-Options",
        "nosniff".parse().unwrap(),
    );
    res.headers_mut().insert(
        "X-Frame-Options",
        "DENY".parse().unwrap(),
    );
    res.headers_mut().insert(
        "X-XSS-Protection",
        "1; mode=block".parse().unwrap(),
    );
    res.headers_mut().insert(
        "Referrer-Policy",
        "strict-origin-when-cross-origin".parse().unwrap(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use salvo::test::ResponseExt;
    use serde_json::json;

    #[tokio::test]
    async fn upgrade_required_renders_402_with_the_entitlement() {
        let mut res = Response::new();
        render_error(&mut res, ApiError::upgrade_required("custom_domains", json!(1), Some(1)));
        assert_eq!(res.status_code, Some(StatusCode::PAYMENT_REQUIRED));
        let body: serde_json::Value = res.take_json().await.unwrap();
        assert_eq!(body["code"], "UPGRADE_REQUIRED");
        assert_eq!(body["entitlement"], json!({ "key": "custom_domains", "value": 1, "usage": 1 }));
    }

    #[tokio::test]
    async fn other_errors_have_no_entitlement() {
        let mut res = Response::new();
        render_error(&mut res, ApiError::forbidden());
        let body: serde_json::Value = res.take_json().await.unwrap();
        assert!(body.get("entitlement").is_none());
    }
}
