//! Admin endpoints for plans, plan assignment and grants. System admins only
//! (Keycloak realm role `admin`). Every change that can alter someone's
//! entitlements is reconciled in the background through the outbox.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use salvo::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::cors_preflight;
use super::plans::{caller, respond, services, uuid_param, PlanServices};
use crate::domain::entities::{
    parse_entitlements, Actor, ApiError, BillingInterval, EntitlementKey, EntitlementValue, Plan, PlanPrice, Result,
};
use crate::domain::traits::PlanInput;
use crate::presentation::middleware::{render_created, render_error, render_no_content, UserExt};

/// `admin/plans` and `admin/users/{user_id}/...`.
pub fn plan_admin_controller() -> Router {
    Router::with_path("admin")
        .push(
            Router::with_path("plans")
                .get(list_plans)
                .post(create_plan)
                .options(cors_preflight)
                .push(
                    Router::with_path("{plan_id}")
                        .get(get_plan)
                        .put(update_plan)
                        .delete(delete_plan)
                        .options(cors_preflight)
                        .push(Router::with_path("preview").post(preview_plan).options(cors_preflight)),
                ),
        )
        .push(
            Router::with_path("users/{user_id}")
                .push(Router::with_path("plan").get(get_user_plan).put(set_user_plan).options(cors_preflight))
                .push(
                    Router::with_path("grants/{key}")
                        .put(set_grant)
                        .delete(delete_grant)
                        .options(cors_preflight),
                ),
        )
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PriceDto {
    amount_cents: i64,
    currency: String,
    interval: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlanDto {
    key: String,
    name: String,
    #[serde(default)]
    price: Option<PriceDto>,
    #[serde(default)]
    is_default: bool,
    #[serde(default)]
    entitlements: BTreeMap<String, Value>,
    /// On an edit: the `updatedAt` of the plan it is based on.
    #[serde(default)]
    updated_at: Option<DateTime<Utc>>,
}

/// The new values to preview.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewDto {
    entitlements: BTreeMap<String, Value>,
}

/// A plan as administrators see it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AdminPlan {
    #[serde(flatten)]
    plan: Plan,
    /// How many users are on it.
    users: u64,
    /// Linked to a payment product, so it can be bought and not deleted.
    linked_to_payment: bool,
}

/// Whether billing sells the plan; false when billing is not configured.
fn linked(services: &PlanServices, plan: &Plan) -> bool {
    services.billing.as_ref().is_some_and(|b| b.is_linked(&plan.key))
}

async fn admin_plans(services: &PlanServices, plans: Vec<Plan>) -> Result<Vec<AdminPlan>> {
    let users = services.plans.user_counts().await?;
    Ok(plans
        .into_iter()
        .map(|plan| AdminPlan {
            users: users.get(&plan.id).copied().unwrap_or(0),
            linked_to_payment: linked(services, &plan),
            plan,
        })
        .collect())
}

impl PlanDto {
    fn into_input(self) -> Result<PlanInput> {
        let key = self.key.trim().to_string();
        if key.is_empty()
            || key.len() > 50
            || !key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        {
            return Err(ApiError::validation("Plan key must be 1-50 characters of a-z, 0-9, '-' or '_'"));
        }
        let name = self.name.trim().to_string();
        if name.is_empty() || name.chars().count() > 100 {
            return Err(ApiError::validation("Plan name must be 1-100 characters"));
        }
        let price = self
            .price
            .map(|p| {
                let currency = p.currency.trim().to_ascii_uppercase();
                if p.amount_cents < 0 {
                    return Err(ApiError::validation("Price must not be negative"));
                }
                if currency.len() != 3 || !currency.chars().all(|c| c.is_ascii_uppercase()) {
                    return Err(ApiError::validation("Currency must be a three-letter code"));
                }
                Ok(PlanPrice { amount_cents: p.amount_cents, currency, interval: BillingInterval::parse(&p.interval)? })
            })
            .transpose()?;
        Ok(PlanInput { key, name, price, is_default: self.is_default, entitlements: parse_entitlements(&self.entitlements)? })
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AssignPlanDto {
    plan_id: Uuid,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantDto {
    value: Value,
}

/// The caller, if they are a system admin (realm role `admin`). Workspace
/// roles do not count.
pub(crate) fn require_admin(depot: &Depot) -> Result<Actor> {
    let profile = depot.user_profile().map_err(|e| ApiError::unauthorized(e.to_string()))?;
    if profile.is_admin() {
        Ok(Actor::new(caller(depot)?, profile.email.clone()))
    } else {
        Err(ApiError::forbidden())
    }
}

pub(super) async fn body<T: serde::de::DeserializeOwned>(req: &mut Request) -> Result<T> {
    req.parse_json().await.map_err(|e| ApiError::validation(e.to_string()))
}

pub(super) fn user_param(req: &Request) -> Result<String> {
    req.param::<String>("user_id")
        .filter(|u| !u.is_empty() && u.len() <= 255)
        .ok_or_else(|| ApiError::validation("Invalid user ID"))
}

fn key_param(req: &Request) -> Result<EntitlementKey> {
    req.param::<String>("key").unwrap_or_default().parse()
}

#[endpoint(operation_id = "admin_list_plans", summary = "List plans", tags("Plans admin"))]
pub async fn list_plans(depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let s = services(depot)?;
        let plans = s.plans.list().await?;
        admin_plans(s, plans).await
    }
    .await;
    respond(res, result);
}

#[endpoint(operation_id = "admin_get_plan", summary = "Get a plan", tags("Plans admin"))]
pub async fn get_plan(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let id = uuid_param(req, "plan_id", "plan")?;
        let s = services(depot)?;
        let plan = s.plans.get(id).await?;
        let mut found = admin_plans(s, plan.into_iter().collect()).await?;
        found.pop().ok_or_else(|| ApiError::not_found("Plan", &id.to_string()))
    }
    .await;
    respond(res, result);
}

#[endpoint(operation_id = "admin_create_plan", summary = "Create a plan", tags("Plans admin"))]
pub async fn create_plan(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let admin = require_admin(depot)?;
        let input = body::<PlanDto>(req).await?.into_input()?;
        services(depot)?.plans.create(&input, &admin).await
    }
    .await;
    match result {
        Ok(plan) => render_created(res, plan),
        Err(e) => render_error(res, e),
    }
}

/// Replaces the plan; if a value changes, everyone on it is reconciled.
#[endpoint(operation_id = "admin_update_plan", summary = "Replace a plan", tags("Plans admin"))]
pub async fn update_plan(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let admin = require_admin(depot)?;
        let id = uuid_param(req, "plan_id", "plan")?;
        let dto = body::<PlanDto>(req).await?;
        let based_on = dto.updated_at;
        let input = dto.into_input()?;
        services(depot)?.plans.update(id, &input, based_on, &admin).await
    }
    .await;
    respond(res, result);
}

/// Counts what replacing the plan's values would do. Stores nothing.
#[endpoint(operation_id = "admin_preview_plan", summary = "Preview the impact of a plan's new values", tags("Plans admin"))]
pub async fn preview_plan(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let id = uuid_param(req, "plan_id", "plan")?;
        let values = parse_entitlements(&body::<PreviewDto>(req).await?.entitlements)?;
        services(depot)?.plans.preview(id, &values).await
    }
    .await;
    respond(res, result);
}

#[endpoint(operation_id = "admin_delete_plan", summary = "Delete a plan nobody is on", tags("Plans admin"))]
pub async fn delete_plan(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let admin = require_admin(depot)?;
        let id = uuid_param(req, "plan_id", "plan")?;
        let s = services(depot)?;
        if s.plans.get(id).await?.is_some_and(|plan| linked(s, &plan)) {
            return Err(ApiError::conflict("The plan is linked to a payment product and cannot be deleted"));
        }
        s.plans.delete(id, &admin).await
    }
    .await;
    match result {
        Ok(()) => render_no_content(res),
        Err(e) => render_error(res, e),
    }
}

/// The user's plan, entitlements, usage and grants.
#[endpoint(operation_id = "admin_get_user_plan", summary = "Get a user's plan", tags("Plans admin"))]
pub async fn get_user_plan(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        require_admin(depot)?;
        let user = user_param(req)?;
        let s = services(depot)?;
        let grants = s.plans.user_plan(&user).await?.ok_or_else(|| ApiError::not_found("User", &user))?.grants;
        let summary = s.entitlements.summary(&user).await?;
        let mut body = serde_json::to_value(summary).map_err(|e| ApiError::internal(e.to_string()))?;
        body["grants"] = serde_json::to_value(grants).map_err(|e| ApiError::internal(e.to_string()))?;
        // A subscriber's plan is set by their subscription and an admin's
        // change lasts only until the next subscription event.
        let managed = match &s.billing {
            Some(billing) => billing.has_subscription(&user).await?,
            None => false,
        };
        body["managedByBilling"] = Value::Bool(managed);
        if managed {
            body["billingNote"] = Value::String(
                "Plan is managed by billing: the next subscription event replaces a plan set here. Use a grant for a lasting override."
                    .into(),
            );
        }
        Ok(body)
    }
    .await;
    respond(res, result);
}

#[endpoint(operation_id = "admin_set_user_plan", summary = "Move a user to a plan", tags("Plans admin"))]
pub async fn set_user_plan(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let admin = require_admin(depot)?;
        let user = user_param(req)?;
        let dto: AssignPlanDto = body(req).await?;
        let s = services(depot)?;
        s.plans.set_user_plan(&user, dto.plan_id, &admin).await?;
        s.entitlements.summary(&user).await
    }
    .await;
    respond(res, result);
}

/// Replaces the plan's value of one key for this user.
#[endpoint(operation_id = "admin_set_grant", summary = "Set a user grant", tags("Plans admin"))]
pub async fn set_grant(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let admin = require_admin(depot)?;
        let user = user_param(req)?;
        let key = key_param(req)?;
        let dto: GrantDto = body(req).await?;
        let value = EntitlementValue::from_json(key, &dto.value)?;
        services(depot)?.plans.set_grant(&user, key, value, &admin).await
    }
    .await;
    respond(res, result);
}

#[endpoint(operation_id = "admin_delete_grant", summary = "Remove a user grant", tags("Plans admin"))]
pub async fn delete_grant(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let admin = require_admin(depot)?;
        let user = user_param(req)?;
        let key = key_param(req)?;
        if services(depot)?.plans.delete_grant(&user, key, &admin).await? {
            Ok(())
        } else {
            Err(ApiError::not_found("Grant", key.as_str()))
        }
    }
    .await;
    match result {
        Ok(()) => render_no_content(res),
        Err(e) => render_error(res, e),
    }
}

#[cfg(test)]
mod tests {
    use super::super::plans::tests::{pro_plan, profile, router};
    use crate::domain::entities::{ApiError, EntitlementGrant, EntitlementKey, EntitlementValue, Plan};
    use crate::domain::traits::{MockPlanRepository, MockWorkspaceRepository, PlanImpact};
    use chrono::Utc;
    use salvo::prelude::*;
    use salvo::test::{ResponseExt, TestClient};
    use serde_json::{json, Value};
    use uuid::Uuid;

    const BASE: &str = "http://localhost/api/v1/admin";

    #[tokio::test]
    async fn non_admins_are_forbidden_everywhere() {
        let service = router(profile("u", false), MockPlanRepository::new(), MockWorkspaceRepository::new());
        let id = Uuid::new_v4();
        let responses = [
            TestClient::get(format!("{BASE}/plans")).send(&service).await,
            TestClient::post(format!("{BASE}/plans")).json(&json!({})).send(&service).await,
            TestClient::put(format!("{BASE}/plans/{id}")).json(&json!({})).send(&service).await,
            TestClient::delete(format!("{BASE}/plans/{id}")).send(&service).await,
            TestClient::post(format!("{BASE}/plans/{id}/preview")).json(&json!({})).send(&service).await,
            TestClient::put(format!("{BASE}/users/x/plan")).json(&json!({ "planId": id })).send(&service).await,
            TestClient::put(format!("{BASE}/users/x/grants/conversions")).json(&json!({ "value": true })).send(&service).await,
            TestClient::delete(format!("{BASE}/users/x/grants/conversions")).send(&service).await,
        ];
        for res in responses {
            assert_eq!(res.status_code, Some(StatusCode::FORBIDDEN));
        }
    }

    #[tokio::test]
    async fn create_rejects_unknown_keys_and_wrong_kinds() {
        let service = router(profile("admin", true), MockPlanRepository::new(), MockWorkspaceRepository::new());
        for (entitlements, named) in [
            (json!({ "links_per_month": 10 }), "links_per_month"),
            (json!({ "conversions": 3 }), "conversions"),
            (json!({ "custom_domains": true }), "custom_domains"),
        ] {
            let mut res = TestClient::post(format!("{BASE}/plans"))
                .json(&json!({ "key": "pro", "name": "Pro", "entitlements": entitlements }))
                .send(&service)
                .await;
            assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST));
            let body: Value = res.take_json().await.unwrap();
            assert!(body["message"].as_str().unwrap().contains(named), "{body}");
        }
    }

    #[tokio::test]
    async fn create_passes_a_validated_plan() {
        let mut plans = MockPlanRepository::new();
        plans
            .expect_create()
            .withf(|input, by| {
                by.id == "admin" && input.key == "team"
                    && input.price.as_ref().is_some_and(|p| p.currency == "EUR" && p.amount_cents == 2900)
                    && input.entitlements.get(&EntitlementKey::CustomDomains) == Some(&EntitlementValue::Limit(None))
            })
            .returning(|_, _| Ok(pro_plan()));
        let service = router(profile("admin", true), plans, MockWorkspaceRepository::new());
        let res = TestClient::post(format!("{BASE}/plans"))
            .json(&json!({
                "key": "team",
                "name": "Team",
                "price": { "amountCents": 2900, "currency": "eur", "interval": "month" },
                "entitlements": { "conversions": true, "custom_domains": null }
            }))
            .send(&service)
            .await;
        assert_eq!(res.status_code, Some(StatusCode::CREATED));
    }

    fn admin_service(plans: MockPlanRepository) -> Service {
        router(profile("admin", true), plans, MockWorkspaceRepository::new())
    }

    #[tokio::test]
    async fn an_edit_passes_the_version_it_is_based_on() {
        let opened = pro_plan();
        let version = serde_json::to_value(&opened).unwrap()["updatedAt"].clone();
        let id = Uuid::new_v4();
        let mut plans = MockPlanRepository::new();
        plans
            .expect_update()
            .withf(move |to, input, based_on, _| *to == id && input.name == "New" && *based_on == Some(opened.updated_at))
            .times(1)
            .returning(|_, _, _, _| Err(ApiError::conflict("changed")));
        plans.expect_update().withf(|_, _, based_on, _| based_on.is_none()).times(1).returning(|_, _, _, _| Ok(pro_plan()));
        let service = admin_service(plans);
        let url = format!("{BASE}/plans/{id}");

        let body = json!({ "key": "pro", "name": "New", "updatedAt": version });
        let res = TestClient::put(&url).json(&body).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::CONFLICT));
        let res = TestClient::put(&url).json(&json!({ "key": "pro", "name": "Pro" })).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK), "optional");
        let body = json!({ "key": "pro", "name": "Pro", "updatedAt": "yesterday" });
        let res = TestClient::put(&url).json(&body).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST));
    }

    /// Plan endpoints for the plan `pro`, linked to a product if `billing`.
    async fn service_with(plans: MockPlanRepository, billing: bool) -> Service {
        use super::super::plans::tests::{billing_services, Inject};
        let mut services = billing_services(None, Default::default()).await;
        services.plans = std::sync::Arc::new(plans);
        if !billing {
            services.billing = None;
        }
        Service::new(
            Router::with_path("api/v1").hoop(Inject { user: profile("admin", true), services }).push(super::plan_admin_controller()),
        )
    }

    #[tokio::test]
    async fn plans_show_their_users_and_payment_link() {
        for billing in [true, false] {
            let mut plans = MockPlanRepository::new();
            let team = || Plan { id: Uuid::from_u128(1), key: "team".into(), ..pro_plan() };
            plans.expect_list().returning(move || Ok(vec![pro_plan(), team()]));
            plans.expect_get().returning(|id| Ok(Some(pro_plan()).filter(|p| p.id == id)));
            plans.expect_user_counts().returning(|| Ok([(Uuid::nil(), 15)].into()));
            let service = service_with(plans, billing).await;

            let body: Value = TestClient::get(format!("{BASE}/plans")).send(&service).await.take_json().await.unwrap();
            assert_eq!((&body[0]["key"], &body[0]["users"]), (&json!("pro"), &json!(15)));
            assert_eq!(body[0]["linkedToPayment"], billing);
            assert_eq!((&body[1]["users"], &body[1]["linkedToPayment"]), (&json!(0), &json!(false)));
            assert!(body[0]["updatedAt"].is_string() && body[0]["entitlements"]["custom_domains"] == 3);

            let mut res = TestClient::get(format!("{BASE}/plans/{}", Uuid::nil())).send(&service).await;
            let body: Value = res.take_json().await.unwrap();
            assert_eq!((&body["users"], &body["linkedToPayment"]), (&json!(15), &json!(billing)));
            let res = TestClient::get(format!("{BASE}/plans/{}", Uuid::new_v4())).send(&service).await;
            assert_eq!(res.status_code, Some(StatusCode::NOT_FOUND));
        }
    }

    #[tokio::test]
    async fn a_linked_plan_cannot_be_deleted() {
        for billing in [true, false] {
            let mut plans = MockPlanRepository::new();
            plans.expect_get().returning(|_| Ok(Some(pro_plan())));
            plans.expect_delete().times(usize::from(!billing)).returning(|_, _| Ok(()));
            let service = service_with(plans, billing).await;
            let mut res = TestClient::delete(format!("{BASE}/plans/{}", Uuid::nil())).send(&service).await;
            if billing {
                assert_eq!(res.status_code, Some(StatusCode::CONFLICT));
                let body: Value = res.take_json().await.unwrap();
                assert!(body["message"].as_str().unwrap().contains("payment product"), "{body}");
            } else {
                assert_eq!(res.status_code, Some(StatusCode::NO_CONTENT));
            }
        }
    }

    #[tokio::test]
    async fn preview_returns_the_impact_of_valid_values() {
        let id = Uuid::new_v4();
        let mut plans = MockPlanRepository::new();
        plans
            .expect_preview()
            .withf(move |plan, values| *plan == id && values.get(&EntitlementKey::Routes) == Some(&EntitlementValue::Limit(Some(20))))
            .returning(|_, _| {
                let mut impact = PlanImpact { users: 120, affected_users: 14, routes_stopping: 230, ..Default::default() };
                impact.suspends.routes = 210;
                Ok(impact)
            });
        plans.expect_preview().returning(|id, _| Err(ApiError::not_found("Plan", &id.to_string())));
        let service = admin_service(plans);
        let url = format!("{BASE}/plans/{id}/preview");

        let body = json!({ "entitlements": { "routes": 20 } });
        let mut res = TestClient::post(&url).json(&body).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        let impact: Value = res.take_json().await.unwrap();
        assert_eq!((&impact["users"], &impact["affectedUsers"], &impact["routesStopping"]), (&json!(120), &json!(14), &json!(230)));
        assert_eq!(impact["suspends"], json!({ "routes": 210, "domains": 0, "workspaces": 0, "members": 0, "conversions": 0 }));
        assert_eq!(impact["losing"], json!({ "conversions": 0, "mcp": 0, "api": 0 }));

        let res = TestClient::post(format!("{BASE}/plans/{}/preview", Uuid::new_v4())).json(&body).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::NOT_FOUND));
        let mut res = TestClient::post(&url).json(&json!({ "entitlements": { "mcp": 5 } })).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST));
        let error: Value = res.take_json().await.unwrap();
        assert!(error["message"].as_str().unwrap().contains("mcp"));
        let res = TestClient::post(&url).json(&json!({})).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST), "the values are required");
    }

    #[test]
    fn the_preview_is_documented() {
        let doc = salvo::oapi::OpenApi::new("t", "1").merge_router(&super::plan_admin_controller());
        let doc: Value = serde_json::from_str(&doc.to_json().unwrap()).unwrap();
        assert!(doc["paths"]["/admin/plans/{plan_id}/preview"]["post"].is_object(), "{}", doc["paths"]);
    }

    async fn admin_plan_view(user: &str, subscribed_user: &str) -> Value {
        use super::super::plans::tests::{billing_services, Inject};
        use crate::domain::entities::Subscription;
        let subscription = Subscription {
            user_id: subscribed_user.into(),
            customer_id: "cus".into(),
            subscription_id: "s1".into(),
            product_id: "prod_pro".into(),
            status: "active".into(),
            current_period_end: None,
            cancel_at_period_end: false,
        };
        let services = billing_services(Some(subscription), Default::default()).await;
        let service = Service::new(
            Router::with_path("api/v1").hoop(Inject { user: profile("admin", true), services }).push(super::plan_admin_controller()),
        );
        let mut res = TestClient::get(format!("{BASE}/users/{user}/plan")).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        res.take_json().await.unwrap()
    }

    #[tokio::test]
    async fn admin_view_flags_a_plan_managed_by_billing() {
        let body = admin_plan_view("u", "u").await;
        assert_eq!(body["managedByBilling"], true);
        assert!(body["billingNote"].as_str().unwrap().contains("grant"));

        let body = admin_plan_view("u", "someone-else").await;
        assert_eq!(body["managedByBilling"], false);
        assert!(body.get("billingNote").is_none());
    }

    #[tokio::test]
    async fn admin_view_without_billing_is_not_managed() {
        let mut plans = MockPlanRepository::new();
        plans.expect_user_plan().returning(|_| Ok(Some(crate::domain::traits::UserPlan { plan: pro_plan(), grants: vec![] })));
        plans.expect_domain_usage().returning(|_| Ok(Default::default()));
        plans.expect_workspace_usage().returning(|_| Ok(Default::default()));
        plans.expect_route_usage().returning(|_| Ok(Default::default()));
        let service = router(profile("admin", true), plans, MockWorkspaceRepository::new());
        let mut res = TestClient::get(format!("{BASE}/users/u/plan")).send(&service).await;
        let body: Value = res.take_json().await.unwrap();
        assert_eq!(body["managedByBilling"], false);
    }

    #[tokio::test]
    async fn grants_are_checked_against_the_key_kind() {
        let mut plans = MockPlanRepository::new();
        plans
            .expect_set_grant()
            .withf(|user, key, value, by| {
                user == "u1" && *key == EntitlementKey::CustomDomains && *value == EntitlementValue::Limit(Some(10)) && by.id == "admin"
            })
            .returning(|user, key, value, by| {
                Ok(EntitlementGrant { user_id: user.into(), key, value, created_by: by.id.clone(), created_at: Utc::now() })
            });
        plans.expect_delete_grant().returning(|_, _, _| Ok(false));
        let service = router(profile("admin", true), plans, MockWorkspaceRepository::new());

        let res = TestClient::put(format!("{BASE}/users/u1/grants/custom_domains")).json(&json!({ "value": 10 })).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::OK));
        let res = TestClient::put(format!("{BASE}/users/u1/grants/custom_domains")).json(&json!({ "value": "lots" })).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST));
        let res = TestClient::put(format!("{BASE}/users/u1/grants/nope")).json(&json!({ "value": 1 })).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::BAD_REQUEST));
        let res = TestClient::delete(format!("{BASE}/users/u1/grants/conversions")).send(&service).await;
        assert_eq!(res.status_code, Some(StatusCode::NOT_FOUND));
    }
}
