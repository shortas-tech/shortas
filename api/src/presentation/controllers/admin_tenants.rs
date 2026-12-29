//! Admin panel endpoints for domains and workspaces. Read-only.

use std::future::Future;
use std::time::Duration;

use chrono::{DateTime, Utc};
use salvo::oapi::ToSchema;
use salvo::prelude::*;
use serde::Serialize;
use tracing::warn;

use super::admin::{cursor, flag, limit, services, text, AdminServices};
use super::cors_preflight;
use super::plan_admin::require_admin;
use super::plans::{respond, uuid_param};
use crate::domain::entities::{ApiError, Result};
use crate::domain::traits::{AdminDomain, CertificateLookup, DnsStatus, DomainFiltersAdmin, WorkspaceFilters};

/// How long a domain's page waits for another service.
const LOOKUP_TIME: Duration = Duration::from_secs(2);

pub(super) fn domains_router() -> Router {
    Router::with_path("domains")
        .get(list_domains)
        .options(cors_preflight)
        .push(Router::with_path("{domain_id}").get(get_domain).options(cors_preflight))
}

pub(super) fn workspaces_router() -> Router {
    Router::with_path("workspaces").get(list_workspaces).options(cors_preflight).push(
        Router::with_path("{workspace_id}")
            .get(get_workspace)
            .options(cors_preflight)
            .push(Router::with_path("members").get(list_members).options(cors_preflight))
            .push(Router::with_path("invitations").get(list_invitations).options(cors_preflight)),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum CertificateState {
    Valid,
    Expired,
    /// The router has none, or none it can read an expiry from.
    None,
    /// The router's API did not answer.
    Unknown,
}

/// The router's certificate for a domain.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DomainCertificate {
    pub state: CertificateState,
    pub expires_at: Option<DateTime<Utc>>,
}

/// The DNS records a custom domain needs, as its owner sees them.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DomainRecords {
    pub txt_name: String,
    pub txt_value: Option<String>,
    /// The name a CNAME record should point at, if there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_name: Option<String>,
    /// An A record must be one of these.
    pub ipv4: Vec<String>,
    /// An AAAA record, if there is one, must be one of these. Not checked if empty.
    pub ipv6: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AdminDomainDetail {
    #[serde(flatten)]
    pub domain: AdminDomain,
    pub certificate: DomainCertificate,
    /// Absent for a shared domain, and when they cannot be read now.
    pub records: Option<DomainRecords>,
}

/// What another service answers in time; a failure is logged as `what`.
async fn lookup<T>(what: &str, domain: &str, answer: impl Future<Output = anyhow::Result<T>>) -> Option<T> {
    match tokio::time::timeout(LOOKUP_TIME, answer).await {
        Ok(Ok(value)) => Some(value),
        Ok(Err(e)) => {
            warn!("Could not read {} for {}: {}", what, domain, e);
            None
        }
        Err(_) => {
            warn!("Could not read {} for {} in time", what, domain);
            None
        }
    }
}

async fn detail(s: &AdminServices, domain: AdminDomain, txt_value: Option<String>) -> AdminDomainDetail {
    let records = async {
        if domain.dns_status == DnsStatus::Shared {
            return None;
        }
        let dns = lookup("DNS settings", &domain.name, s.verifier.get_dns_config()).await?;
        Some(DomainRecords {
            txt_name: format!("{}.{}", dns.txt_record_name, domain.name),
            txt_value,
            target_name: dns.target_name,
            ipv4: dns.allowed_ipv4,
            ipv6: dns.allowed_ipv6,
        })
    };
    let expiry = lookup("the certificate", &domain.name, s.router.certificate_expiry(&domain.name));
    let (expiry, records) = tokio::join!(expiry, records);
    let certificate = match expiry {
        Some(Some(at)) => {
            let state = if at > Utc::now() { CertificateState::Valid } else { CertificateState::Expired };
            DomainCertificate { state, expires_at: Some(at) }
        }
        Some(None) => DomainCertificate { state: CertificateState::None, expires_at: None },
        None => DomainCertificate { state: CertificateState::Unknown, expires_at: None },
    };
    AdminDomainDetail { domain, certificate, records }
}

/// Domains of every user and shared ones, newest first. Filters: `status`
/// (verified, failed, pending or shared), `suspended` (true or false),
/// `owner_id`, `q` (part of the name or the owner's email), and
/// `cursor` from the previous page.
#[endpoint(
    operation_id = "admin_list_domains",
    summary = "List domains",
    tags("Admin"),
    parameters(
        ("status" = Option<String>, Query, description = "verified, failed, pending or shared"),
        ("suspended" = Option<bool>, Query, description = "Only domains suspended by plan, or only others"),
        ("owner_id" = Option<String>, Query, description = "Only domains of this user"),
        ("q" = Option<String>, Query, description = "Part of the name or the owner's email"),
        ("cursor" = Option<String>, Query, description = "`next_cursor` of the previous page"),
        ("limit" = Option<i64>, Query, description = "Entries on a page: 50, at most 200")
    )
)]
pub async fn list_domains(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let dns_status = text(req, "status")
            .map(|s| {
                DnsStatus::parse(&s)
                    .ok_or_else(|| ApiError::validation("status must be verified, failed, pending or shared"))
            })
            .transpose()?;
        let filters = DomainFiltersAdmin {
            q: text(req, "q"),
            dns_status,
            suspended: flag(req, "suspended")?,
            owner_id: text(req, "owner_id"),
            cursor: cursor(req)?,
            limit: limit(req),
        };
        services(depot)?.repo.domains(filters).await
    }
    .await;
    respond(res, result);
}

/// One domain, with its certificate in the router and the DNS records it
/// needs. Either is unknown when the service that has it doesn't answer.
#[endpoint(operation_id = "admin_get_domain", summary = "Get a domain", tags("Admin"))]
pub async fn get_domain(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result: Result<AdminDomainDetail> = async {
        require_admin(depot)?;
        let id = uuid_param(req, "domain_id", "domain")?;
        let s = services(depot)?;
        let (domain, txt_value) =
            s.repo.domain(id).await?.ok_or_else(|| ApiError::not_found("Domain", &id.to_string()))?;
        Ok(detail(s, domain, txt_value).await)
    }
    .await;
    respond(res, result);
}

/// Workspaces, newest first, with their Owner and counts. Filters:
/// `suspended` (true or false), `owner_id`, `q` (part of the name or
/// the Owner's email), and `cursor` from the previous page.
#[endpoint(
    operation_id = "admin_list_workspaces",
    summary = "List workspaces",
    tags("Admin"),
    parameters(
        ("suspended" = Option<bool>, Query, description = "Only workspaces suspended by plan, or only others"),
        ("owner_id" = Option<String>, Query, description = "Only workspaces of this user"),
        ("q" = Option<String>, Query, description = "Part of the name or the Owner's email"),
        ("cursor" = Option<String>, Query, description = "`next_cursor` of the previous page"),
        ("limit" = Option<i64>, Query, description = "Entries on a page: 50, at most 200")
    )
)]
pub async fn list_workspaces(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let filters = WorkspaceFilters {
            q: text(req, "q"),
            suspended: flag(req, "suspended")?,
            owner_id: text(req, "owner_id"),
            cursor: cursor(req)?,
            limit: limit(req),
        };
        services(depot)?.repo.workspaces(filters).await
    }
    .await;
    respond(res, result);
}

/// One workspace, with its Owner and counts.
#[endpoint(operation_id = "admin_get_workspace", summary = "Get a workspace", tags("Admin"))]
pub async fn get_workspace(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let id = uuid_param(req, "workspace_id", "workspace")?;
        services(depot)?.repo.workspace(id).await?.ok_or_else(|| ApiError::not_found("Workspace", &id.to_string()))
    }
    .await;
    respond(res, result);
}

/// A workspace's members, longest-standing first. `cursor` from the previous
/// page.
#[endpoint(
    operation_id = "admin_list_members",
    summary = "List a workspace's members",
    tags("Admin"),
    parameters(
        ("cursor" = Option<String>, Query, description = "`next_cursor` of the previous page"),
        ("limit" = Option<i64>, Query, description = "Entries on a page: 50, at most 200")
    )
)]
pub async fn list_members(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let id = uuid_param(req, "workspace_id", "workspace")?;
        services(depot)?.repo.members(id, cursor(req)?, limit(req)).await
    }
    .await;
    respond(res, result);
}

/// A workspace's invitations that can still be accepted, newest first,
/// without their tokens. `cursor` from the previous page.
#[endpoint(
    operation_id = "admin_list_invitations",
    summary = "List a workspace's pending invitations",
    tags("Admin"),
    parameters(
        ("cursor" = Option<String>, Query, description = "`next_cursor` of the previous page"),
        ("limit" = Option<i64>, Query, description = "Entries on a page: 50, at most 200")
    )
)]
pub async fn list_invitations(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let id = uuid_param(req, "workspace_id", "workspace")?;
        services(depot)?.repo.invitations(id, cursor(req)?, limit(req)).await
    }
    .await;
    respond(res, result);
}

#[cfg(test)]
mod tests {
    use super::super::admin::tests::{admin_router, admin_router_reading, unblocked_users, BASE};
    use super::*;
    use crate::domain::traits::{AdminWorkspace, MockAdminRepository, Page};
    use crate::presentation::controllers::plans::tests::profile;
    use salvo::test::{ResponseExt, TestClient};
    use serde_json::{json, Value};
    use uuid::Uuid;
    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn domain(status: DnsStatus) -> AdminDomain {
        AdminDomain {
            id: Uuid::nil(),
            name: "go.acme.com".into(),
            dns_status: status,
            dns_reason: Some("txt_record_mismatch".into()),
            last_check_at: None,
            next_check_at: None,
            plan_suspended: false,
            owner_id: Some("u1".into()),
            owner_email: None,
            owner_blocked: false,
            routes: 3,
            created_at: Utc::now(),
        }
    }

    fn empty<T>() -> Result<Page<T>> {
        Ok(Page { items: vec![], next_cursor: None })
    }

    async fn status(service: &Service, url: &str) -> Option<StatusCode> {
        TestClient::get(format!("{BASE}/{url}")).send(service).await.status_code
    }

    #[tokio::test]
    async fn domains_pass_their_filters() {
        let mut repo = MockAdminRepository::new();
        repo.expect_domains()
            .withf(|f| {
                f.q.as_deref() == Some("acme")
                    && f.dns_status == Some(DnsStatus::Failed)
                    && f.suspended == Some(true)
                    && f.owner_id.as_deref() == Some("u1")
                    && f.limit == 20
            })
            .times(1)
            .returning(|_| Ok(Page { items: vec![domain(DnsStatus::Failed)], next_cursor: Some("n".into()) }));
        let service = admin_router(profile("admin", true), repo);
        let mut res = TestClient::get(format!("{BASE}/domains?q=acme&status=failed&suspended=true&owner_id=u1&limit=20")).send(&service).await;
        let body: Value = res.take_json().await.unwrap();
        assert_eq!((&body["items"][0]["dns_status"], &body["next_cursor"]), (&json!("failed"), &json!("n")));
        for bad in ["status=ok", "suspended=yes", "cursor=nope"] {
            assert_eq!(status(&service, &format!("domains?{bad}")).await, Some(StatusCode::BAD_REQUEST), "{bad}");
        }
    }

    #[tokio::test]
    async fn workspaces_pass_their_filters() {
        let mut repo = MockAdminRepository::new();
        repo.expect_workspaces()
            .withf(|f| f.q.as_deref() == Some("mark") && f.suspended == Some(false) && f.owner_id.as_deref() == Some("u1"))
            .times(1)
            .returning(|_| empty());
        let service = admin_router(profile("admin", true), repo);
        assert_eq!(status(&service, "workspaces?q=mark&suspended=false&owner_id=u1").await, Some(StatusCode::OK));
        for bad in ["suspended=1", "cursor=nope"] {
            assert_eq!(status(&service, &format!("workspaces?{bad}")).await, Some(StatusCode::BAD_REQUEST), "{bad}");
        }
    }

    /// The page of a domain, with the router's API answering `certificate`
    /// and domain-verifier `dns`.
    async fn page(of: DnsStatus, certificate: ResponseTemplate, dns: ResponseTemplate) -> Value {
        let upstream = MockServer::start().await;
        Mock::given(path("/v1/certificates/go.acme.com/status")).respond_with(certificate).mount(&upstream).await;
        Mock::given(path("/v1/dns-config")).respond_with(dns).mount(&upstream).await;
        let mut repo = MockAdminRepository::new();
        repo.expect_domain().returning(move |_| Ok(Some((domain(of), Some("shortas-verify=1".into())))));
        let service = admin_router_reading(profile("admin", true), repo, unblocked_users(), &upstream.uri());
        let mut res = TestClient::get(format!("{BASE}/domains/{}", Uuid::nil())).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        res.take_json().await.unwrap()
    }

    fn expiring(at: Value) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({ "domain": "go.acme.com", "owner_id": null, "expires_at": at }))
    }

    fn dns() -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(
            json!({ "txt_record_name": "_shortas-domain-challenge", "allowed_ipv4": ["203.0.113.7"], "allowed_ipv6": [], "target_name": "links.example.net" }),
        )
    }

    #[tokio::test]
    async fn a_domain_shows_its_certificate_and_records() {
        for (answer, state, expires) in [
            (expiring(json!("2099-03-01T00:00:00Z")), "valid", json!("2099-03-01T00:00:00Z")),
            (expiring(json!("2020-03-01T00:00:00Z")), "expired", json!("2020-03-01T00:00:00Z")),
            (expiring(Value::Null), "none", Value::Null),
            (ResponseTemplate::new(404), "none", Value::Null),
            (ResponseTemplate::new(500), "unknown", Value::Null),
        ] {
            let body = page(DnsStatus::Failed, answer, dns()).await;
            assert_eq!(body["certificate"], json!({ "state": state, "expires_at": expires }));
            assert_eq!((&body["name"], &body["dns_reason"]), (&json!("go.acme.com"), &json!("txt_record_mismatch")));
            assert_eq!(
                body["records"],
                json!({
                    "txt_name": "_shortas-domain-challenge.go.acme.com", "txt_value": "shortas-verify=1",
                    "target_name": "links.example.net", "ipv4": ["203.0.113.7"], "ipv6": [],
                })
            );
        }
    }

    #[tokio::test]
    async fn services_that_do_not_answer_in_time_leave_the_rest() {
        let slow = Duration::from_secs(20);
        let started = std::time::Instant::now();
        let body = page(DnsStatus::Verified, expiring(Value::Null).set_delay(slow), dns().set_delay(slow)).await;
        assert!(started.elapsed() < Duration::from_secs(4), "both are asked at once: {:?}", started.elapsed());
        assert_eq!((&body["certificate"]["state"], &body["records"]), (&json!("unknown"), &Value::Null));
        assert_eq!(body["routes"], 3);
    }

    #[tokio::test]
    async fn a_shared_domain_has_no_records_to_set() {
        let body = page(DnsStatus::Shared, ResponseTemplate::new(404), dns()).await;
        assert_eq!((&body["dns_status"], &body["records"]), (&json!("shared"), &Value::Null));
    }

    #[tokio::test]
    async fn unknown_and_malformed_ids() {
        let mut repo = MockAdminRepository::new();
        repo.expect_domain().returning(|_| Ok(None));
        repo.expect_workspace().returning(|_| Ok(None));
        repo.expect_members().returning(|id, _, _| Err(ApiError::not_found("Workspace", &id.to_string())));
        let service = admin_router(profile("admin", true), repo);
        let id = Uuid::new_v4();
        for url in [format!("domains/{id}"), format!("workspaces/{id}"), format!("workspaces/{id}/members")] {
            assert_eq!(status(&service, &url).await, Some(StatusCode::NOT_FOUND), "{url}");
        }
        for url in ["domains/go.acme.com", "workspaces/mine", "workspaces/mine/invitations"] {
            assert_eq!(status(&service, url).await, Some(StatusCode::BAD_REQUEST), "{url}");
        }
    }

    #[tokio::test]
    async fn a_workspace_with_its_paged_members_and_invitations() {
        let id = Uuid::new_v4();
        let mut repo = MockAdminRepository::new();
        repo.expect_workspace().returning(|id| {
            Ok(Some(AdminWorkspace {
                id,
                name: "Marketing".into(),
                kind: "User".into(),
                owner_id: None,
                owner_email: None,
                owner_blocked: false,
                members: 2,
                routes: 5,
                plan_suspended: true,
                created_at: Utc::now(),
            }))
        });
        repo.expect_members().withf(move |w, c, limit| *w == id && c.is_some() && *limit == 10).times(1).returning(|_, _, _| empty());
        repo.expect_invitations().withf(move |w, c, limit| *w == id && c.is_none() && *limit == 50).times(1).returning(|_, _, _| empty());
        let service = admin_router(profile("admin", true), repo);
        let mut res = TestClient::get(format!("{BASE}/workspaces/{id}")).send(&service).await;
        let body: Value = res.take_json().await.unwrap();
        assert_eq!((&body["type"], &body["plan_suspended"]), (&json!("User"), &json!(true)));
        assert_eq!(status(&service, &format!("workspaces/{id}/members?limit=10&cursor=1_{id}")).await, Some(StatusCode::OK));
        assert_eq!(status(&service, &format!("workspaces/{id}/invitations")).await, Some(StatusCode::OK));
    }
}
