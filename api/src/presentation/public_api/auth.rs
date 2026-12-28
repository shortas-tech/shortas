//! Checks the API key of a request.

use salvo::http::header::AUTHORIZATION;
use salvo::http::Method;
use salvo::prelude::*;
use uuid::Uuid;

use super::Refusal;
use crate::domain::entities::{ApiError, ErrorCode, Result};
use crate::presentation::middleware::{DepotExt, RateLimitKey};

/// What a request with a key may do: act as the key's creator, in one
/// workspace. It has no roles of the identity provider, so a key never gives
/// the rights of a system administrator.
#[derive(Debug, Clone)]
pub struct KeyContext {
    pub key_id: String,
    pub workspace_id: Uuid,
    pub user_id: String,
    pub can_write: bool,
}

/// Lets only requests with a working key through.
pub struct KeyAuth;

async fn authenticate(req: &Request, depot: &Depot) -> Result<KeyContext> {
    let app = depot.app_state().map_err(|e| ApiError::internal(e.to_string()))?;
    // Without a bearer token this is empty, which is refused like a wrong key.
    let presented = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, token)| token.trim())
        .unwrap_or_default();
    let key = app.api_key_service.authenticate(presented).await?;
    if !key.can_write && req.method() != Method::GET {
        return Err(ApiError::new(ErrorCode::ApiKeyReadOnly, "This API key can only read. Use one that can write."));
    }
    Ok(KeyContext { key_id: key.id, workspace_id: key.workspace_id, user_id: key.user_id, can_write: key.can_write })
}

#[async_trait]
impl Handler for KeyAuth {
    async fn handle(&self, req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
        match authenticate(req, depot).await {
            Ok(context) => {
                tracing::info!(api_key = %context.key_id, method = %req.method(), path = req.uri().path(), "Public API request");
                depot.insert_typed(RateLimitKey(context.user_id.clone()));
                depot.insert_typed(context);
                ctrl.call_next(req, depot, res).await;
            }
            Err(error) => {
                Refusal::from(error).render(res);
                ctrl.skip_rest();
            }
        }
    }
}
