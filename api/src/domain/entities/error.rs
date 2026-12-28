//! Error types for the management API.

use salvo::oapi::ToSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Error codes that map to specific HTTP status codes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub enum ErrorCode {
    /// 400 Bad Request - Invalid input or validation failure.
    ValidationError,
    /// 401 Unauthorized - Authentication required.
    Unauthorized,
    /// 401 Unauthorized - The API key is unknown, malformed, expired or revoked.
    ApiKeyInvalid,
    /// 403 Forbidden - A read-only API key was used to change something.
    ApiKeyReadOnly,
    /// 403 Forbidden - Insufficient permissions.
    Forbidden,
    /// 403 Forbidden - A system admin blocked this account.
    AccountSuspended,
    /// 403 Forbidden - The caller has not accepted the current Terms.
    TermsNotAccepted,
    /// 404 Not Found - Resource doesn't exist.
    NotFound,
    /// 402 Payment Required - The owner's plan does not allow this.
    UpgradeRequired,
    /// 409 Conflict - Resource already exists or state conflict.
    Conflict,
    /// 422 Unprocessable Entity - Semantic validation failure.
    UnprocessableEntity,
    /// 429 Too Many Requests - Rate limit exceeded.
    RateLimitExceeded,
    /// 500 Internal Server Error - Unexpected error.
    InternalError,
    /// 502 Bad Gateway - External service failure.
    ExternalServiceError,
    /// 503 Service Unavailable - Temporary unavailability.
    ServiceUnavailable,
}

impl ErrorCode {
    /// Get the HTTP status code for this error code.
    pub fn status_code(&self) -> u16 {
        match self {
            ErrorCode::ValidationError => 400,
            ErrorCode::Unauthorized | ErrorCode::ApiKeyInvalid => 401,
            ErrorCode::ApiKeyReadOnly => 403,
            ErrorCode::UpgradeRequired => 402,
            ErrorCode::Forbidden => 403,
            ErrorCode::AccountSuspended => 403,
            ErrorCode::TermsNotAccepted => 403,
            ErrorCode::NotFound => 404,
            ErrorCode::Conflict => 409,
            ErrorCode::UnprocessableEntity => 422,
            ErrorCode::RateLimitExceeded => 429,
            ErrorCode::InternalError => 500,
            ErrorCode::ExternalServiceError => 502,
            ErrorCode::ServiceUnavailable => 503,
        }
    }

    /// Get the error code as a string.
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorCode::ValidationError => "VALIDATION_ERROR",
            ErrorCode::Unauthorized => "UNAUTHORIZED",
            ErrorCode::ApiKeyInvalid => "API_KEY_INVALID",
            ErrorCode::ApiKeyReadOnly => "API_KEY_READ_ONLY",
            ErrorCode::UpgradeRequired => "UPGRADE_REQUIRED",
            ErrorCode::Forbidden => "FORBIDDEN",
            ErrorCode::AccountSuspended => "ACCOUNT_SUSPENDED",
            ErrorCode::TermsNotAccepted => "TERMS_NOT_ACCEPTED",
            ErrorCode::NotFound => "NOT_FOUND",
            ErrorCode::Conflict => "CONFLICT",
            ErrorCode::UnprocessableEntity => "UNPROCESSABLE_ENTITY",
            ErrorCode::RateLimitExceeded => "RATE_LIMIT_EXCEEDED",
            ErrorCode::InternalError => "INTERNAL_ERROR",
            ErrorCode::ExternalServiceError => "EXTERNAL_SERVICE_ERROR",
            ErrorCode::ServiceUnavailable => "SERVICE_UNAVAILABLE",
        }
    }
}

/// API error with code and message.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, Error)]
#[error("{message}")]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// Set on `UpgradeRequired`: which entitlement refused the action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entitlement: Option<Box<EntitlementDenial>>,
}

/// The entitlement behind an `UpgradeRequired` error.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EntitlementDenial {
    /// Entitlement key, e.g. `custom_domains`.
    pub key: String,
    /// The owner's value: true/false for flags, a number or null (unlimited) for limits.
    #[salvo(schema(value_type = Object))]
    pub value: serde_json::Value,
    /// Current usage, for limits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<u64>,
}

impl ApiError {
    /// Create a new API error.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: None,
            entitlement: None,
        }
    }

    /// Create a new API error with details.
    pub fn with_details(code: ErrorCode, message: impl Into<String>, details: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: Some(details.into()),
            entitlement: None,
        }
    }

    /// The owner's plan does not allow this action.
    pub fn upgrade_required(key: &str, value: serde_json::Value, usage: Option<u64>) -> Self {
        let message = match usage {
            Some(usage) => format!("The plan's '{key}' limit ({value}) is reached ({usage} in use)"),
            None => format!("The plan does not include '{key}'"),
        };
        Self {
            entitlement: Some(Box::new(EntitlementDenial { key: key.to_string(), value, usage })),
            ..Self::new(ErrorCode::UpgradeRequired, message)
        }
    }

    /// The caller's account is blocked by a system admin.
    pub fn account_suspended() -> Self {
        Self::new(
            ErrorCode::AccountSuspended,
            "This account is suspended. Contact support to have it reviewed.",
        )
    }

    /// The caller has to accept the current Terms in the dashboard first.
    pub fn terms_not_accepted(dashboard_url: &str) -> Self {
        Self::new(
            ErrorCode::TermsNotAccepted,
            format!("The current Terms have not been accepted. Open the Shortas dashboard to accept them: {dashboard_url}"),
        )
    }

    /// Create a validation error.
    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ValidationError, message)
    }

    /// Create a validation error for a required field.
    pub fn required(field: &str) -> Self {
        Self::validation(format!("Field '{}' is required", field))
    }

    /// Create an unauthorized error.
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unauthorized, message)
    }

    /// Create a forbidden error.
    pub fn forbidden() -> Self {
        Self::new(ErrorCode::Forbidden, "You don't have permission to perform this action")
    }

    /// Create a not found error.
    pub fn not_found(entity: &str, id: &str) -> Self {
        Self::new(ErrorCode::NotFound, format!("{} with id '{}' not found", entity, id))
    }

    /// Create a conflict error.
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, message)
    }

    /// Create an internal error.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InternalError, message)
    }

    /// Create an external service error.
    pub fn external_service(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ExternalServiceError, message)
    }

    /// Get the HTTP status code.
    pub fn status_code(&self) -> u16 {
        self.code.status_code()
    }
}

/// Result type for API operations.
pub type Result<T> = std::result::Result<T, ApiError>;

/// Extension trait for Option to convert to Result.
pub trait OptionExt<T> {
    /// Convert Option to Result with not found error.
    fn ok_or_not_found(self, entity: &str, id: &str) -> Result<T>;
}

impl<T> OptionExt<T> for Option<T> {
    fn ok_or_not_found(self, entity: &str, id: &str) -> Result<T> {
        self.ok_or_else(|| ApiError::not_found(entity, id))
    }
}

/// Extension trait for std::result::Result to map errors.
pub trait ResultExt<T, E> {
    /// Map any error to an internal API error.
    fn map_internal_err(self, message: &str) -> Result<T>;

    /// Map any error to an external service error.
    fn map_external_err(self, message: &str) -> Result<T>;
}

impl<T, E: std::fmt::Display> ResultExt<T, E> for std::result::Result<T, E> {
    fn map_internal_err(self, message: &str) -> Result<T> {
        self.map_err(|e| ApiError::with_details(ErrorCode::InternalError, message, e.to_string()))
    }

    fn map_external_err(self, message: &str) -> Result<T> {
        self.map_err(|e| ApiError::with_details(ErrorCode::ExternalServiceError, message, e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_code_status() {
        assert_eq!(ErrorCode::ValidationError.status_code(), 400);
        assert_eq!(ErrorCode::Forbidden.status_code(), 403);
        assert_eq!(ErrorCode::UpgradeRequired.status_code(), 402);
        assert_eq!(ErrorCode::NotFound.status_code(), 404);
        assert_eq!(ErrorCode::InternalError.status_code(), 500);
    }

    #[test]
    fn test_api_error_creation() {
        let err = ApiError::not_found("Route", "123");
        assert_eq!(err.code, ErrorCode::NotFound);
        assert!(err.message.contains("Route"));
        assert!(err.message.contains("123"));
    }

    #[test]
    fn test_api_error_required_and_forbidden() {
        let err = ApiError::required("name");
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert!(err.message.contains("name"));

        let err = ApiError::forbidden();
        assert_eq!(err.code, ErrorCode::Forbidden);
    }

    #[test]
    fn test_option_ext() {
        let none: Option<String> = None;
        let result = none.ok_or_not_found("Route", "123");
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().code, ErrorCode::NotFound);

        let some = Some("value".to_string());
        let result = some.ok_or_not_found("Route", "123");
        assert!(result.is_ok());
    }

    #[test]
    fn test_result_ext() {
        let err: std::result::Result<(), &str> = Err("database error");
        let result: Result<()> = err.map_internal_err("Failed to query database");
        assert!(result.is_err());
        let api_err = result.unwrap_err();
        assert_eq!(api_err.code, ErrorCode::InternalError);
        assert!(api_err.details.is_some());

        let err: std::result::Result<(), &str> = Err("timeout");
        let result: Result<()> = err.map_external_err("Failed to call upstream service");
        assert_eq!(result.unwrap_err().code, ErrorCode::ExternalServiceError);
    }
}
