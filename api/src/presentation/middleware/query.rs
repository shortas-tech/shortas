//! Query parameters: which ones a request knows, and reading periods.

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, NaiveDate, Utc};
use salvo::http::Method;
use salvo::oapi::OpenApi;
use salvo::prelude::*;

use super::render_error;
use crate::domain::entities::{ApiError, Result};

/// An error for the first query parameter that isn't one of `known`.
pub fn refuse_unknown_query(req: &Request, known: &[impl AsRef<str>]) -> Result<()> {
    let Some(unknown) = req.queries().keys().find(|name| !known.iter().any(|k| k.as_ref() == name.as_str())) else {
        return Ok(());
    };
    let known: Vec<&str> = known.iter().map(AsRef::as_ref).collect();
    let known = if known.is_empty() { "none".to_string() } else { known.join(", ") };
    Err(ApiError::validation(format!("Unknown parameter '{unknown}'. Known here: {known}")))
}

/// Refuses query parameters that a request's OpenAPI description doesn't
/// list, so that a typing mistake in a filter doesn't silently return
/// everything. A parameter missing in the description therefore doesn't work.
#[derive(Debug, Clone)]
pub struct DescribedQuery(HashMap<(String, String), Vec<String>>);

impl DescribedQuery {
    /// The parameters of every request in `router`.
    pub fn of(router: &Router) -> Self {
        let doc = OpenApi::new("", "").merge_router(router);
        let doc = serde_json::to_value(&doc).expect("the API description is JSON");
        let mut known = HashMap::new();
        for (path, methods) in doc["paths"].as_object().into_iter().flatten() {
            for (method, request) in methods.as_object().into_iter().flatten() {
                let names: BTreeSet<String> = request["parameters"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|p| p["in"] == "query")
                    .filter_map(|p| p["name"].as_str().map(str::to_string))
                    .collect();
                known.insert((method.to_uppercase(), path.trim_matches('/').to_string()), names.into_iter().collect());
            }
        }
        Self(known)
    }
}

#[async_trait]
impl Handler for DescribedQuery {
    async fn handle(&self, req: &mut Request, depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
        if req.method() != Method::OPTIONS {
            let request = (req.method().to_string(), req.matched_path().trim_matches('/').to_string());
            let known = self.0.get(&request).map(Vec::as_slice).unwrap_or_default();
            if let Err(e) = refuse_unknown_query(req, known) {
                render_error(res, e);
                ctrl.skip_rest();
                return;
            }
        }
        ctrl.call_next(req, depot, res).await;
    }
}

/// A date (YYYY-MM-DD) parameter. Empty counts as absent.
pub fn date_param(req: &Request, name: &str) -> Result<Option<NaiveDate>> {
    given(req, name)
        .map(|v| v.parse().map_err(|_| ApiError::validation(format!("{name} must be a date (YYYY-MM-DD)"))))
        .transpose()
}

/// A time (RFC 3339) parameter. Empty counts as absent.
pub fn time_param(req: &Request, name: &str) -> Result<Option<DateTime<Utc>>> {
    given(req, name)
        .map(|v| {
            DateTime::parse_from_rfc3339(&v)
                .map(|t| t.with_timezone(&Utc))
                .map_err(|_| ApiError::validation(format!("{name} must be an RFC 3339 time")))
        })
        .transpose()
}

fn given(req: &Request, name: &str) -> Option<String> {
    req.query::<String>(name).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use salvo::test::{ResponseExt, TestClient};

    #[endpoint(parameters(("page_size" = Option<i32>, Query, description = "x"), ("q" = Option<String>, Query, description = "x")))]
    async fn list() -> &'static str {
        "list"
    }

    #[endpoint(parameters(("id" = String, Path, description = "x")))]
    async fn single() -> &'static str {
        "single"
    }

    #[endpoint(parameters(("id" = String, Path, description = "x"), ("from" = Option<String>, Query, description = "x")))]
    async fn below() -> &'static str {
        "below"
    }

    #[handler]
    async fn preflight(res: &mut Response) {
        res.status_code(StatusCode::NO_CONTENT);
    }

    fn service() -> Service {
        let things = Router::with_path("things").get(list).options(preflight).push(
            Router::with_path("{id}").get(single).push(Router::with_path("stats").get(below)),
        );
        let router = Router::with_path("api/v1").push(things);
        let query = DescribedQuery::of(&router);
        Service::new(router.hoop(query))
    }

    async fn get(path: &str) -> (u16, String) {
        let mut res = TestClient::get(format!("http://localhost/api/v1/{path}")).send(&service()).await;
        (res.status_code.unwrap().as_u16(), res.take_string().await.unwrap())
    }

    #[tokio::test]
    async fn each_request_knows_its_own_parameters() {
        for (path, answer) in [
            ("things", "list"),
            ("things?page_size=5&q=x", "list"),
            ("things/7", "single"),
            ("things/7/stats?from=2026-12-01", "below"),
        ] {
            assert_eq!(get(path).await, (200, answer.to_string()), "{path}");
        }
    }

    #[tokio::test]
    async fn unknown_parameters_are_refused_by_name() {
        for (path, unknown, known) in [
            ("things?pageSize=5", "'pageSize'", "page_size, q"),
            ("things?q=x&from=1", "'from'", "page_size, q"),
            ("things/7?q=x", "'q'", "none"),
            ("things/7/stats?q=x", "'q'", "from"),
        ] {
            let (status, body) = get(path).await;
            assert_eq!(status, 400, "{path}");
            assert!(body.contains(unknown) && body.contains(&format!("Known here: {known}")), "{path}: {body}");
        }
    }

    #[tokio::test]
    async fn preflight_requests_are_not_checked() {
        let res = TestClient::options("http://localhost/api/v1/things?x=1").send(&service()).await;
        assert_eq!(res.status_code, Some(StatusCode::NO_CONTENT));
    }

    #[test]
    fn dates_and_times_are_read_or_refused() {
        let req = |query: &str| {
            let mut req = Request::default();
            *req.uri_mut() = format!("http://localhost/?{query}").parse().unwrap();
            req
        };
        let day = NaiveDate::from_ymd_opt(2026, 12, 1);
        assert_eq!(date_param(&req("from=2026-12-01"), "from").unwrap(), day);
        let at = time_param(&req("from=2026-12-01T10:00:00%2B02:00"), "from").unwrap().unwrap();
        assert_eq!(at.to_rfc3339(), "2026-12-01T08:00:00+00:00");
        for absent in ["", "from=", "to=2026-12-01"] {
            assert_eq!(date_param(&req(absent), "from").unwrap(), None, "{absent}");
            assert_eq!(time_param(&req(absent), "from").unwrap(), None, "{absent}");
        }
        for bad in ["from=01.12.2026", "from=2026-13-01"] {
            for error in [date_param(&req(bad), "from").unwrap_err(), time_param(&req(bad), "from").unwrap_err()] {
                assert_eq!(error.status_code(), 400);
                assert!(error.message.starts_with("from must be"), "{}", error.message);
            }
        }
    }
}
