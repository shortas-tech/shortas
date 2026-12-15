//! Conversion statistics: access, the request the aggregator needs, and the
//! summaries that span conversions.

use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{Duration, NaiveDate, Utc};
use futures::stream::{self, StreamExt, TryStreamExt};
use rust_decimal::Decimal;
use salvo::oapi::ToSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use super::{ConversionService, EntitlementService};
use crate::domain::entities::{ApiError, Conversion, ConversionStatus, Result};
use crate::domain::traits::ConversionStatsSource;

/// Statistics a conversion has, as path segments.
pub const STATS_KINDS: [&str; 10] = [
    "summary",
    "timeseries",
    "funnel",
    "time-to-convert",
    "routes",
    "geographic",
    "devices",
    "browsers",
    "sources",
    "variants",
];

/// Longest period, in days.
pub const MAX_STATS_DAYS: i64 = 366;
/// Period when none is given: the last 30 days, today included.
pub const DEFAULT_STATS_DAYS: i64 = 30;
/// Aggregator requests in flight for one summary across conversions.
const CONCURRENCY: usize = 8;

/// Period and segment, as the dashboard sends them.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct StatsParams {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub route_id: Option<String>,
    pub country: Option<String>,
    pub device: Option<String>,
    pub browser: Option<String>,
}

impl StatsParams {
    /// The period, defaulting to the last 30 days.
    fn period(&self) -> Result<(NaiveDate, NaiveDate)> {
        let today = Utc::now().date_naive();
        let to = self.to.unwrap_or(today);
        let from = self.from.unwrap_or(to - Duration::days(DEFAULT_STATS_DAYS - 1));
        if from > to {
            return Err(ApiError::validation("from is after to"));
        }
        if (to - from).num_days() + 1 > MAX_STATS_DAYS {
            return Err(ApiError::validation(format!(
                "The period is longer than {MAX_STATS_DAYS} days"
            )));
        }
        Ok((from, to))
    }
}

/// Totals of one period across conversions. Revenue is never added across
/// currencies.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceTotals {
    pub conversions: u64,
    /// Net revenue by currency. Decimal strings.
    pub revenue: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConversionRef {
    pub id: Uuid,
    pub name: String,
    pub status: ConversionStatus,
    pub currency: String,
}

/// One conversion's key figures.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConversionSummaryItem {
    pub conversion: ConversionRef,
    /// As `GET .../stats/summary` returns it.
    #[salvo(schema(value_type = Object))]
    pub summary: Value,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceConversionSummary {
    pub current: WorkspaceTotals,
    pub previous: WorkspaceTotals,
    /// Each conversion that is not a draft.
    pub items: Vec<ConversionSummaryItem>,
}

pub struct ConversionStatsService {
    conversions: Arc<ConversionService>,
    source: Arc<dyn ConversionStatsSource>,
    entitlements: Arc<EntitlementService>,
}

impl ConversionStatsService {
    pub fn new(
        conversions: Arc<ConversionService>,
        source: Arc<dyn ConversionStatsSource>,
        entitlements: Arc<EntitlementService>,
    ) -> Self {
        Self { conversions, source, entitlements }
    }

    /// One kind of statistics for one conversion, for members of its
    /// workspace.
    pub async fn stats(
        &self,
        workspace_id: Uuid,
        conversion_id: Uuid,
        kind: &str,
        params: &StatsParams,
        user_id: &str,
    ) -> Result<Value> {
        if !STATS_KINDS.contains(&kind) {
            return Err(ApiError::not_found("Statistics", kind));
        }
        let period = params.period()?;
        let conversion = self.conversions.get(workspace_id, conversion_id, user_id).await?;
        self.entitlements.require_workspace_analytics(workspace_id).await?;
        self.read(&conversion, kind, period, params).await
    }

    /// Key figures of each conversion covering the route, counting only
    /// that route's clicks.
    pub async fn route_summary(
        &self,
        workspace_id: Uuid,
        route_id: Uuid,
        params: &StatsParams,
        user_id: &str,
    ) -> Result<Vec<ConversionSummaryItem>> {
        let period = params.period()?;
        let conversions: Vec<Conversion> = self
            .conversions
            .list(workspace_id, user_id)
            .await?
            .into_iter()
            .filter(|c| c.status != ConversionStatus::Draft && covers(c, route_id))
            .collect();
        self.entitlements.require_workspace_analytics(workspace_id).await?;
        let params = StatsParams {
            route_id: Some(route_id.to_string()),
            country: None,
            device: None,
            browser: None,
            ..params.clone()
        };
        self.summaries(conversions, period, &params).await
    }

    /// Conversions and revenue across the workspace's conversions.
    pub async fn workspace_summary(
        &self,
        workspace_id: Uuid,
        params: &StatsParams,
        user_id: &str,
    ) -> Result<WorkspaceConversionSummary> {
        let period = params.period()?;
        let conversions: Vec<Conversion> = self
            .conversions
            .list(workspace_id, user_id)
            .await?
            .into_iter()
            .filter(|c| c.status != ConversionStatus::Draft)
            .collect();
        self.entitlements.require_workspace_analytics(workspace_id).await?;
        let items = self.summaries(conversions, period, &StatsParams::default()).await?;
        Ok(WorkspaceConversionSummary {
            current: add_up(&items, "current")?,
            previous: add_up(&items, "previous")?,
            items,
        })
    }

    async fn summaries(
        &self,
        conversions: Vec<Conversion>,
        period: (NaiveDate, NaiveDate),
        params: &StatsParams,
    ) -> Result<Vec<ConversionSummaryItem>> {
        stream::iter(conversions)
            .map(|c| async move {
                let summary = self.read(&c, "summary", period, params).await?;
                Ok::<_, ApiError>(ConversionSummaryItem {
                    conversion: ConversionRef {
                        id: c.id,
                        name: c.definition.name.clone(),
                        status: c.status,
                        currency: c.definition.currency.clone(),
                    },
                    summary,
                })
            })
            .buffered(CONCURRENCY)
            .try_collect()
            .await
    }

    async fn read(
        &self,
        conversion: &Conversion,
        kind: &str,
        period: (NaiveDate, NaiveDate),
        params: &StatsParams,
    ) -> Result<Value> {
        let request = aggregator_request(conversion, period, params);
        let value = self
            .source
            .conversion_stats(conversion.workspace_id, conversion.id, kind, &request)
            .await
            .map_err(|e| {
                tracing::error!("Reading conversion statistics failed: {e:#}");
                ApiError::external_service("Conversion statistics are unavailable")
            })?;
        Ok(camel_case(value))
    }
}

fn covers(conversion: &Conversion, route_id: Uuid) -> bool {
    conversion
        .definition
        .route_filter
        .as_ref()
        .is_none_or(|routes| routes.contains(&route_id))
}

/// What the aggregator needs to know about the conversion.
fn aggregator_request(conversion: &Conversion, (from, to): (NaiveDate, NaiveDate), p: &StatsParams) -> Value {
    let d = &conversion.definition;
    let routes: Vec<String> = d
        .route_filter
        .iter()
        .flatten()
        .map(Uuid::to_string)
        .collect();
    let steps: Vec<&str> = d.steps.iter().map(|s| s.key.as_str()).collect();
    let non_empty = |v: &Option<String>| v.clone().filter(|v| !v.is_empty());
    json!({
        "from": from,
        "to": to,
        "routes": routes,
        "window_days": d.window_days,
        "steps": steps,
        "segment": {
            "route_id": non_empty(&p.route_id),
            "country": non_empty(&p.country),
            "device": non_empty(&p.device),
            "browser": non_empty(&p.browser),
        },
    })
}

/// Adds up conversions and per-currency revenue of camel-cased summaries.
fn add_up(items: &[ConversionSummaryItem], period: &str) -> Result<WorkspaceTotals> {
    let bad = || ApiError::internal("Unexpected conversion summary");
    let mut conversions = 0;
    let mut revenue: BTreeMap<String, Decimal> = BTreeMap::new();
    for item in items {
        let figures = &item.summary[period];
        conversions += figures["conversions"].as_u64().ok_or_else(bad)?;
        for c in figures["currencies"].as_array().ok_or_else(bad)? {
            let currency = c["currency"].as_str().ok_or_else(bad)?;
            let net: Decimal = c["netRevenue"]
                .as_str()
                .and_then(|v| v.parse().ok())
                .ok_or_else(bad)?;
            *revenue.entry(currency.to_string()).or_default() += net;
        }
    }
    Ok(WorkspaceTotals {
        conversions,
        revenue: revenue
            .into_iter()
            .map(|(c, v)| (c, v.normalize().to_string()))
            .collect(),
    })
}

/// Renames snake_case object keys to camelCase, as the rest of this API
/// writes them. Other keys, such as currency codes and dates, are unchanged.
fn camel_case(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| (camel_key(&k), camel_case(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(camel_case).collect()),
        other => other,
    }
}

fn camel_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    let mut upper = false;
    for ch in key.chars() {
        if ch == '_' && !out.is_empty() {
            upper = true;
        } else if upper {
            out.extend(ch.to_uppercase());
            upper = false;
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::services::CoverageSignal;
    use crate::domain::entities::conversion::tests::definition;
    use crate::domain::entities::{ConversionDefinition, ErrorCode, UserWorkspace};
    use crate::domain::traits::{
        MockCertificateLookup, MockConversionRepository, MockConversionStatsSource,
        MockDomainRepository, MockWorkspaceRepository,
    };
    use std::sync::Mutex;

    fn conversion(name: &str, status: ConversionStatus, d: ConversionDefinition) -> Conversion {
        let mut c = Conversion::new(Uuid::new_v4(), ConversionDefinition { name: name.into(), ..d }, "Owner".into()).0;
        c.status = status;
        c
    }

    fn summary(conversions: u64, currencies: &[(&str, &str)]) -> Value {
        let currencies: Vec<Value> = currencies
            .iter()
            .map(|(c, v)| json!({"currency": c, "conversions": 1, "net_revenue": v}))
            .collect();
        json!({
            "current": {"conversions": conversions, "currencies": currencies},
            "previous": {"conversions": 0, "currencies": []},
            "incomplete_from": "2026-03-01",
        })
    }

    struct Setup {
        conversions: Vec<Conversion>,
        /// Summary by conversion name.
        summaries: Vec<(&'static str, Value)>,
    }

    /// The workspace Owner is over a `monthly_clicks` limit of 10.
    fn over_click_limit() -> Arc<EntitlementService> {
        use crate::domain::entities::{EntitlementKey, EntitlementValue, Plan};
        use crate::domain::traits::{MockClickCounter, MockPlanRepository, UserPlan};
        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().returning(|_| {
            Ok(Some(UserPlan {
                plan: Plan {
                    id: Uuid::nil(),
                    key: "free".into(),
                    name: "Free".into(),
                    price: None,
                    is_default: true,
                    entitlements: [(EntitlementKey::MonthlyClicks, EntitlementValue::Limit(Some(10)))].into(),
                    created_at: Utc::now(),
                    updated_at: Utc::now(),
                },
                grants: vec![],
            }))
        });
        let mut workspaces = MockWorkspaceRepository::new();
        workspaces.expect_get_owner_user_id().returning(|_| Ok(Some("Owner".into())));
        let mut clicks = MockClickCounter::new();
        clicks.expect_clicks_between().returning(|_, _, _| Ok(11));
        Arc::new(EntitlementService::new(Arc::new(plans), Arc::new(workspaces)).with_clicks(Arc::new(clicks)))
    }

    type Calls = Arc<Mutex<Vec<(Uuid, String, Value)>>>;

    impl Setup {
        fn build(self) -> (ConversionStatsService, Calls) {
            self.build_with(crate::application::services::entitlement_service::tests::no_entitlements())
        }

        fn build_with(self, entitlements: Arc<EntitlementService>) -> (ConversionStatsService, Calls) {
            let mut workspaces = MockWorkspaceRepository::new();
            workspaces.expect_get_membership().returning(|w, user| {
                Ok(["Owner", "Admin", "Member"]
                    .contains(&user)
                    .then(|| UserWorkspace::new(user.into(), w, user.into())))
            });
            let mut repo = MockConversionRepository::new();
            let all = self.conversions.clone();
            repo.expect_list().returning(move |_| Ok(all.clone()));
            let all = self.conversions.clone();
            repo.expect_get()
                .returning(move |_, id| Ok(all.iter().find(|c| c.id == id).cloned()));
            let service = Arc::new(ConversionService::new(
                Arc::new(repo),
                Arc::new(workspaces),
                Arc::new(MockDomainRepository::new()),
                Arc::new(MockCertificateLookup::new()),
                CoverageSignal::default(),
                crate::application::services::entitlement_service::tests::no_entitlements(),
            ));
            let calls: Calls = Arc::default();
            let recorded = calls.clone();
            let names: Vec<(Uuid, String)> =
                self.conversions.iter().map(|c| (c.id, c.definition.name.clone())).collect();
            let summaries = self.summaries;
            let mut source = MockConversionStatsSource::new();
            source.expect_conversion_stats().returning(move |_, id, kind, request| {
                recorded.lock().unwrap().push((id, kind.to_string(), request.clone()));
                let name = names.iter().find(|(i, _)| *i == id).map(|(_, n)| n.clone()).unwrap();
                Ok(summaries
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(|| json!({"snake_case": {"EUR": "1"}})))
            });
            (ConversionStatsService::new(service, Arc::new(source), entitlements), calls)
        }
    }

    fn one(c: &Conversion) -> Setup {
        Setup { conversions: vec![c.clone()], summaries: vec![] }
    }

    #[tokio::test]
    async fn members_read_and_outsiders_do_not() {
        let c = conversion("Purchase", ConversionStatus::Active, definition());
        let w = c.workspace_id;
        for user in ["Owner", "Admin", "Member"] {
            let (s, calls) = one(&c).build();
            let v = s.stats(w, c.id, "funnel", &StatsParams::default(), user).await.unwrap();
            assert_eq!(v, json!({"snakeCase": {"EUR": "1"}}), "keys camel-cased, currencies kept");
            assert_eq!(calls.lock().unwrap().len(), 1);
        }
        let (s, calls) = one(&c).build();
        let e = s.stats(w, c.id, "summary", &StatsParams::default(), "Outsider").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
        let e = s.workspace_summary(w, &StatsParams::default(), "Outsider").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
        let e = s.route_summary(w, Uuid::new_v4(), &StatsParams::default(), "Outsider").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
        assert!(calls.lock().unwrap().is_empty(), "nothing read for outsiders");
    }

    #[tokio::test]
    async fn over_the_click_limit_analytics_are_refused_and_nothing_is_read() {
        let c = conversion("Purchase", ConversionStatus::Active, definition());
        let w = c.workspace_id;
        let (s, calls) = one(&c).build_with(over_click_limit());
        let is_click_limit =
            |e: ApiError| e.code == ErrorCode::UpgradeRequired && e.entitlement.is_some_and(|d| d.key == "monthly_clicks");
        assert!(is_click_limit(s.stats(w, c.id, "summary", &StatsParams::default(), "Member").await.unwrap_err()));
        assert!(is_click_limit(s.workspace_summary(w, &StatsParams::default(), "Member").await.unwrap_err()));
        assert!(is_click_limit(s.route_summary(w, Uuid::new_v4(), &StatsParams::default(), "Member").await.unwrap_err()));
        assert!(calls.lock().unwrap().is_empty());

        // Outsiders still learn nothing beyond not found.
        let e = s.stats(w, c.id, "summary", &StatsParams::default(), "Outsider").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
    }

    #[tokio::test]
    async fn unknown_statistics_and_long_periods_are_refused() {
        let c = conversion("Purchase", ConversionStatus::Active, definition());
        let (s, _) = one(&c).build();
        let e = s.stats(c.workspace_id, c.id, "referrers", &StatsParams::default(), "Member").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
        let p = StatsParams {
            from: Some("2025-01-01".parse().unwrap()),
            to: Some("2026-01-02".parse().unwrap()),
            ..Default::default()
        };
        let e = s.stats(c.workspace_id, c.id, "summary", &p, "Member").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::ValidationError);
        let p = StatsParams { from: Some("2026-02-01".parse().unwrap()), to: Some("2026-01-01".parse().unwrap()), ..Default::default() };
        let e = s.stats(c.workspace_id, c.id, "summary", &p, "Member").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::ValidationError);
    }

    #[tokio::test]
    async fn the_request_carries_the_definition_and_segment() {
        let route = Uuid::new_v4();
        let d = ConversionDefinition { route_filter: Some(vec![route]), window_days: 14, ..definition() };
        let c = conversion("Purchase", ConversionStatus::Active, d);
        let (s, calls) = one(&c).build();
        let p = StatsParams {
            from: Some("2026-03-01".parse().unwrap()),
            to: Some("2026-03-31".parse().unwrap()),
            country: Some("DE".into()),
            device: Some(String::new()),
            ..Default::default()
        };
        s.stats(c.workspace_id, c.id, "summary", &p, "Member").await.unwrap();
        let (_, kind, request) = calls.lock().unwrap().remove(0);
        assert_eq!(kind, "summary");
        assert_eq!(
            request,
            json!({
                "from": "2026-03-01", "to": "2026-03-31", "routes": [route.to_string()],
                "window_days": 14, "steps": ["cart", "purchase"],
                "segment": {"route_id": null, "country": "DE", "device": null, "browser": null},
            })
        );

        // Default period: the last 30 days.
        s.stats(c.workspace_id, c.id, "summary", &StatsParams::default(), "Member").await.unwrap();
        let (_, _, request) = calls.lock().unwrap().remove(0);
        let today = Utc::now().date_naive();
        assert_eq!(request["to"], json!(today));
        assert_eq!(request["from"], json!(today - Duration::days(29)));

        // A conversion without a route filter covers every route.
        let all = conversion("All", ConversionStatus::Active, definition());
        let request = aggregator_request(&all, (today, today), &StatsParams::default());
        assert_eq!(request["routes"], json!([]));
    }

    #[tokio::test]
    async fn workspace_revenue_adds_up_per_currency() {
        let w = Uuid::new_v4();
        let mut a = conversion("A", ConversionStatus::Active, definition());
        let mut b = conversion("B", ConversionStatus::Paused, definition());
        let mut draft = conversion("Draft", ConversionStatus::Draft, definition());
        for c in [&mut a, &mut b, &mut draft] {
            c.workspace_id = w;
        }
        let (s, calls) = Setup {
            conversions: vec![a, b, draft],
            summaries: vec![
                ("A", summary(3, &[("EUR", "10.5"), ("USD", "4")])),
                ("B", summary(2, &[("EUR", "0.25")])),
            ],
        }
        .build();
        let r = s.workspace_summary(w, &StatsParams::default(), "Member").await.unwrap();
        assert_eq!(r.current.conversions, 5);
        assert_eq!(
            r.current.revenue,
            BTreeMap::from([("EUR".into(), "10.75".into()), ("USD".into(), "4".into())])
        );
        assert_eq!(r.previous, WorkspaceTotals::default());
        assert_eq!(r.items.iter().map(|i| i.conversion.name.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(calls.lock().unwrap().len(), 2, "drafts are not read");
    }

    #[tokio::test]
    async fn route_summary_covers_only_conversions_of_that_route() {
        let w = Uuid::new_v4();
        let route = Uuid::new_v4();
        let mut all = conversion("All", ConversionStatus::Active, definition());
        let mut mine = conversion(
            "Mine",
            ConversionStatus::Active,
            ConversionDefinition { route_filter: Some(vec![route]), ..definition() },
        );
        let mut other = conversion(
            "Other",
            ConversionStatus::Active,
            ConversionDefinition { route_filter: Some(vec![Uuid::new_v4()]), ..definition() },
        );
        for c in [&mut all, &mut mine, &mut other] {
            c.workspace_id = w;
        }
        let (s, calls) = Setup {
            conversions: vec![all, mine, other],
            summaries: vec![("All", summary(1, &[])), ("Mine", summary(1, &[]))],
        }
        .build();
        let p = StatsParams { country: Some("DE".into()), ..Default::default() };
        let r = s.route_summary(w, route, &p, "Member").await.unwrap();
        assert_eq!(r.iter().map(|i| i.conversion.name.as_str()).collect::<Vec<_>>(), ["All", "Mine"]);
        for (_, kind, request) in calls.lock().unwrap().iter() {
            assert_eq!(kind, "summary");
            assert_eq!(request["segment"]["route_id"], json!(route.to_string()));
            assert_eq!(request["segment"]["country"], Value::Null, "only the route filter applies");
        }
    }

    #[test]
    fn keys_become_camel_case() {
        assert_eq!(camel_key("incomplete_from"), "incompleteFrom");
        assert_eq!(camel_key("median_ms"), "medianMs");
        assert_eq!(camel_key("EUR"), "EUR");
        assert_eq!(camel_key("2026-03-01"), "2026-03-01");
        assert_eq!(camel_key("<1h"), "<1h");
    }
}
