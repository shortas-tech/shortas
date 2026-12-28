//! Answers and errors of the public API.

use salvo::prelude::*;
use serde::Serialize;
use serde_json::{json, Value};

use super::number;
use crate::application::links::{entries_message, BatchError, EntryError, MAX_PAGE_SIZE};
use crate::domain::entities::{ApiError, ErrorCode, Result};

/// Shown for failures that are ours. Their details are logged, never sent.
const INTERNAL_MESSAGE: &str = "Shortas could not complete this request. Try again later.";
const DEFAULT_PAGE_SIZE: i32 = 20;

pub type Reply = std::result::Result<Answer, Refusal>;

/// A successful answer.
pub struct Answer {
    status: StatusCode,
    body: Option<Value>,
}

impl Answer {
    pub fn ok(body: impl Serialize) -> Reply {
        Self::with(StatusCode::OK, body)
    }

    pub fn created(body: impl Serialize) -> Reply {
        Self::with(StatusCode::CREATED, body)
    }

    pub fn empty() -> Reply {
        Ok(Self { status: StatusCode::NO_CONTENT, body: None })
    }

    fn with(status: StatusCode, body: impl Serialize) -> Reply {
        let body = serde_json::to_value(body).map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(Self { status, body: Some(body) })
    }
}

#[async_trait]
impl Writer for Answer {
    async fn write(self, _req: &mut Request, _depot: &mut Depot, res: &mut Response) {
        res.status_code(self.status);
        if let Some(body) = self.body {
            res.render(Json(body));
        }
    }
}

/// An error answer: `code` and `message`, `entitlement` for plan limits, and
/// `entries` for the failing routes of a batch.
pub struct Refusal {
    error: ApiError,
    entries: Vec<EntryError>,
}

impl From<ApiError> for Refusal {
    fn from(error: ApiError) -> Self {
        Self { error, entries: Vec::new() }
    }
}

impl From<BatchError> for Refusal {
    fn from(error: BatchError) -> Self {
        match error {
            BatchError::Request(error) => error.into(),
            BatchError::Entries(entries) => Self { error: ApiError::validation(entries_message(&entries)), entries },
        }
    }
}

impl Refusal {
    pub fn render(self, res: &mut Response) {
        let error = self.error;
        let internal =
            matches!(error.code, ErrorCode::InternalError | ErrorCode::ExternalServiceError | ErrorCode::ServiceUnavailable);
        let message = if internal {
            tracing::error!(code = error.code.as_str(), message = %error.message, details = ?error.details, "Public API request failed");
            INTERNAL_MESSAGE.to_string()
        } else {
            error.message.clone()
        };
        let mut body = json!({ "code": error.code.as_str(), "message": message });
        if let Some(denial) = &error.entitlement {
            body["entitlement"] = json!({ "key": denial.key, "value": denial.value, "usage": denial.usage });
        }
        if !self.entries.is_empty() {
            body["entries"] = json!(self.entries);
        }
        res.status_code(StatusCode::from_u16(error.status_code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR));
        res.render(Json(body));
    }
}

#[async_trait]
impl Writer for Refusal {
    async fn write(self, _req: &mut Request, _depot: &mut Depot, res: &mut Response) {
        self.render(res);
    }
}

/// The page a list request asks for.
#[derive(Clone, Copy)]
pub struct Page {
    pub page: i32,
    pub size: i32,
}

impl Page {
    pub fn of(req: &Request) -> Result<Self> {
        Ok(Self {
            page: number(req, "page", 1, i32::MAX)?,
            size: number(req, "page_size", DEFAULT_PAGE_SIZE, MAX_PAGE_SIZE)?,
        })
    }

    /// One page of a list, `total` long altogether.
    pub fn answer(self, data: Vec<impl Serialize>, total: i64) -> Reply {
        let size = i64::from(self.size);
        Answer::ok(json!({
            "data": data,
            "pagination": {
                "page": self.page,
                "page_size": self.size,
                "total": total,
                "pages": (total + size - 1) / size,
            },
        }))
    }

    /// The page out of a list that is read whole.
    pub fn slice(self, all: Vec<impl Serialize>) -> Reply {
        let total = all.len() as i64;
        let skip = (i64::from(self.page) - 1) * i64::from(self.size);
        let data = all.into_iter().skip(usize::try_from(skip).unwrap_or(usize::MAX)).take(self.size as usize).collect();
        self.answer(data, total)
    }
}
