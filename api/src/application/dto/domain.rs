//! Domain DTOs for API requests and responses.

use salvo::oapi::ToSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::entities::{CertificateState, RouteDomain};

/// The certificate of a verified domain, as last reported.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DomainCertificateDto {
    pub state: CertificateState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
}

/// Domain response DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DomainDto {
    pub id: String,
    pub name: String,
    pub owner_id: String,
    pub is_shared: bool,
    pub verification_status: String,
    pub verification_reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_verification_check: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_verification_check: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_index_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_not_found_url: Option<String>,
    /// Value the owner must publish in the domain's TXT challenge record.
    /// Absent for shared domains and domains added before it existed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub txt_challenge_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    /// Only for a verified domain that isn't shared.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certificate: Option<DomainCertificateDto>,
    /// The owner's plan allows fewer domains: its links are served as blocked.
    pub suspended_by_plan: bool,
}

impl DomainDto {
    pub fn from_entity(domain: RouteDomain) -> Self {
        Self {
            suspended_by_plan: domain.suspended_by_plan,
            certificate: domain.certificate_state(chrono::Utc::now()).map(|state| DomainCertificateDto {
                state,
                expires_at: domain.certificate_expires_at.map(|dt| dt.to_rfc3339()),
            }),
            id: domain.id.to_string(),
            name: domain.name,
            owner_id: domain.owner_id,
            is_shared: domain.is_shared,
            verification_status: domain.verification_status.as_str().to_string(),
            verification_reason: domain.verification_reason,
            last_verification_check: domain.last_verification_check.map(|dt| dt.to_rfc3339()),
            next_verification_check: domain.next_verification_check.map(|dt| dt.to_rfc3339()),
            custom_index_url: domain.custom_index_url,
            custom_not_found_url: domain.custom_not_found_url,
            txt_challenge_value: domain.txt_challenge_value,
            created_at: domain.created_at.map(|dt| dt.to_rfc3339()),
        }
    }
}

/// A minimal domain reference, just enough for a dashboard link.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DomainSummaryDto {
    pub id: String,
    pub name: String,
    pub verification_status: String,
}

impl DomainSummaryDto {
    pub fn from_entity(domain: RouteDomain) -> Self {
        Self {
            id: domain.id.to_string(),
            name: domain.name,
            verification_status: domain.verification_status.as_str().to_string(),
        }
    }
}

/// Count and short sample of a user's not-yet-verified domains.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DomainAttentionDto {
    pub unverified_count: i64,
    pub domains: Vec<DomainSummaryDto>,
}

/// Domain creation request DTO.
///
/// There is no `is_shared`: shared domains come only from the administrators'
/// `shared_domains` setting. A request that sends it is refused, like any
/// other unknown field.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateDomainDto {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_index_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_not_found_url: Option<String>,
}

impl CreateDomainDto {
    pub fn to_entity(self, owner_id: &str) -> RouteDomain {
        let mut domain = RouteDomain::new(self.name, owner_id.to_string());
        domain.custom_index_url = self.custom_index_url;
        domain.custom_not_found_url = self.custom_not_found_url;
        domain
    }
}

/// Domain update request DTO.
///
/// Sharing cannot be changed here; see `CreateDomainDto`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateDomainDto {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_index_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_not_found_url: Option<String>,
}

impl UpdateDomainDto {
    pub fn apply_to(self, mut domain: RouteDomain) -> RouteDomain {
        if let Some(url) = self.custom_index_url {
            domain.custom_index_url = Some(url);
        }
        if let Some(url) = self.custom_not_found_url {
            domain.custom_not_found_url = Some(url);
        }
        domain
    }
}

/// Custom index/404 page response DTO, keyed by domain name rather than ID
/// to match the dashboard's Custom Pages dialog, which only has the domain
/// name on hand.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CustomPagesDto {
    pub domain_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_index_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_not_found_url: Option<String>,
}

impl CustomPagesDto {
    pub fn from_entity(domain: &RouteDomain) -> Self {
        Self {
            domain_name: domain.name.clone(),
            custom_index_url: domain.custom_index_url.clone(),
            custom_not_found_url: domain.custom_not_found_url.clone(),
        }
    }
}

/// Custom index/404 page update request. The dashboard always sends both
/// fields on every save (a string, or `null` to use the default page), so
/// unlike `UpdateDomainDto` this is a full replace of both fields rather
/// than a merge-patch — no need to distinguish "omitted" from "null".
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateCustomPagesDto {
    #[serde(default)]
    pub custom_index_url: Option<String>,
    #[serde(default)]
    pub custom_not_found_url: Option<String>,
}

impl UpdateCustomPagesDto {
    pub fn apply_to(self, mut domain: RouteDomain) -> RouteDomain {
        domain.custom_index_url = self.custom_index_url;
        domain.custom_not_found_url = self.custom_not_found_url;
        domain
    }
}

/// Domain verification request.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct VerifyDomainDto {
    pub domain_id: String,
}

impl VerifyDomainDto {
    pub fn parse_id(&self) -> Result<Uuid, String> {
        Uuid::parse_str(&self.domain_id).map_err(|_| "Invalid domain_id".to_string())
    }
}

/// Pagination metadata matching C# API format.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DomainPaginationDto {
    pub page: i32,
    pub page_size: i32,
    pub total_count: i64,
    pub total_pages: i32,
}

/// Paginated domains response matching C# API format.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PaginatedDomainsDto {
    pub data: Vec<DomainDto>,
    pub pagination: DomainPaginationDto,
}

impl PaginatedDomainsDto {
    pub fn new(domains: Vec<DomainDto>, page: i32, page_size: i32, total_count: i64) -> Self {
        let total_pages = ((total_count as f64) / (page_size as f64)).ceil() as i32;
        Self {
            data: domains,
            pagination: DomainPaginationDto {
                page,
                page_size,
                total_count,
                total_pages,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::DomainVerificationStatus;

    #[test]
    fn asking_for_a_shared_domain_is_refused() {
        let error = serde_json::from_str::<CreateDomainDto>(r#"{"name":"bank.example","is_shared":true}"#).unwrap_err();
        assert!(error.to_string().contains("`is_shared`"), "{error}");
        let error = serde_json::from_str::<UpdateDomainDto>(r#"{"is_shared":true}"#).unwrap_err();
        assert!(error.to_string().contains("`is_shared`"), "{error}");
    }

    #[test]
    fn domain_dto_exposes_txt_challenge_value() {
        let mut domain = RouteDomain::new("example.com".into(), "owner-1".into());
        domain.txt_challenge_value = Some("shortas-verify=0123456789abcdef0123456789abcdef".into());
        let json = serde_json::to_value(DomainDto::from_entity(domain)).unwrap();
        assert_eq!(json["txt_challenge_value"], "shortas-verify=0123456789abcdef0123456789abcdef");
    }

    #[test]
    fn a_verified_domain_carries_its_certificate_state() {
        let now = chrono::Utc::now();
        let in_days = |days| Some(now + chrono::Duration::days(days));
        let failed = Some(now);
        for (expires_at, failed_at, state) in [
            (None, None, "issuing"),
            (None, failed, "failed"),
            (in_days(20), None, "valid"),
            (in_days(20), failed, "valid"), // a renewal failed in time
            (in_days(-1), None, "expired"),
            (in_days(-1), failed, "expired"),
        ] {
            let domain = RouteDomain {
                verification_status: DomainVerificationStatus::Verified,
                certificate_expires_at: expires_at,
                certificate_failed_at: failed_at,
                ..RouteDomain::new("example.com".into(), "owner-1".into())
            };
            let json = serde_json::to_value(DomainDto::from_entity(domain.clone())).unwrap();
            assert_eq!(json["certificate"]["state"], state, "{expires_at:?} {failed_at:?}");
            assert_eq!(json["certificate"].get("expires_at").is_some(), expires_at.is_some());

            for other in [
                RouteDomain { is_shared: true, ..domain.clone() },
                RouteDomain { verification_status: DomainVerificationStatus::Failed, ..domain.clone() },
                RouteDomain { verification_status: DomainVerificationStatus::Pending, ..domain },
            ] {
                let json = serde_json::to_value(DomainDto::from_entity(other)).unwrap();
                assert!(json.get("certificate").is_none(), "{json}");
            }
        }
    }

    #[test]
    fn domain_dto_omits_missing_txt_challenge_value() {
        let domain = RouteDomain::new("example.com".into(), "owner-1".into());
        let json = serde_json::to_value(DomainDto::from_entity(domain)).unwrap();
        assert!(json.get("txt_challenge_value").is_none());
    }

    #[test]
    fn domain_dto_schema_includes_txt_challenge_value() {
        let mut components = salvo::oapi::Components::new();
        let schema = <DomainDto as ToSchema>::to_schema(&mut components);
        let text = format!(
            "{}{}",
            serde_json::to_string(&schema).unwrap(),
            serde_json::to_string(&components).unwrap()
        );
        assert!(text.contains("txt_challenge_value"), "schema: {text}");
    }

    #[test]
    fn update_custom_pages_reads_the_dashboards_body() {
        let dto: UpdateCustomPagesDto = serde_json::from_str(
            r#"{"custom_index_url":"https://example.com/welcome","custom_not_found_url":null}"#,
        )
        .unwrap();
        assert_eq!(dto.custom_index_url, Some("https://example.com/welcome".to_string()));
        assert_eq!(dto.custom_not_found_url, None);
    }

    #[test]
    fn test_update_custom_pages_dto_apply_to_sets_both_fields() {
        let domain = RouteDomain::new("example.com".to_string(), "owner-1".to_string());
        let dto = UpdateCustomPagesDto {
            custom_index_url: Some("https://example.com/welcome".to_string()),
            custom_not_found_url: Some("https://example.com/404".to_string()),
        };
        let updated = dto.apply_to(domain);
        assert_eq!(updated.custom_index_url, Some("https://example.com/welcome".to_string()));
        assert_eq!(updated.custom_not_found_url, Some("https://example.com/404".to_string()));
    }
}
