//! Plans and the entitlements they grant.
//!
//! An entitlement key is either a flag (on/off) or a limit (a count, or
//! unlimited). A plan gives each key a value; a user grant replaces the plan's
//! value for one key; a key with neither takes its most restrictive value.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;
use uuid::Uuid;

use super::error::{ApiError, Result};

/// Whether a key is switched on/off or counts resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntitlementKind {
    Flag,
    Limit,
}

/// The entitlement keys the system knows. Adding one is a code change.
///
/// The landing page's pricing section (`ui/landing/src/components/Pricing.tsx`)
/// shows the seeded Free, Pro and Agency values of these keys. When a seed value or a
/// key changes, update that page too: migrations cannot carry the reminder,
/// because sqlx refuses to run once an applied migration file is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntitlementKey {
    /// Conversion tracking in the owner's workspaces.
    Conversions,
    /// Custom domains the user owns (shared domains do not count).
    CustomDomains,
    /// Workspaces the user owns, besides their personal workspace.
    Workspaces,
    /// Members (and pending invitations) per workspace, besides the Owner.
    WorkspaceMembers,
    /// Routes in all the workspaces the user owns, personal one included.
    Routes,
    /// Clicks on the user's routes since the start of the calendar month (UTC).
    MonthlyClicks,
    /// Using Shortas from AI assistants through the remote MCP server.
    Mcp,
    /// Using a workspace from own programs, with API keys.
    Api,
}

impl EntitlementKey {
    pub const ALL: [EntitlementKey; 8] = [
        EntitlementKey::Conversions,
        EntitlementKey::CustomDomains,
        EntitlementKey::Workspaces,
        EntitlementKey::WorkspaceMembers,
        EntitlementKey::Routes,
        EntitlementKey::MonthlyClicks,
        EntitlementKey::Mcp,
        EntitlementKey::Api,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            EntitlementKey::Conversions => "conversions",
            EntitlementKey::CustomDomains => "custom_domains",
            EntitlementKey::Workspaces => "workspaces",
            EntitlementKey::WorkspaceMembers => "workspace_members",
            EntitlementKey::Routes => "routes",
            EntitlementKey::MonthlyClicks => "monthly_clicks",
            EntitlementKey::Mcp => "mcp",
            EntitlementKey::Api => "api",
        }
    }

    pub fn kind(&self) -> EntitlementKind {
        match self {
            EntitlementKey::Conversions | EntitlementKey::Mcp | EntitlementKey::Api => EntitlementKind::Flag,
            EntitlementKey::CustomDomains
            | EntitlementKey::Workspaces
            | EntitlementKey::WorkspaceMembers
            | EntitlementKey::Routes
            | EntitlementKey::MonthlyClicks => EntitlementKind::Limit,
        }
    }
}

impl fmt::Display for EntitlementKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for EntitlementKey {
    type Err = ApiError;

    fn from_str(s: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|k| k.as_str() == s)
            .ok_or_else(|| ApiError::validation(format!("Unknown entitlement key '{s}'")))
    }
}

/// A key's value: a flag, or a limit where `None` means unlimited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntitlementValue {
    Flag(bool),
    Limit(Option<u64>),
}

impl EntitlementValue {
    /// Parse a stored or submitted JSON value for `key`, checking its kind.
    pub fn from_json(key: EntitlementKey, value: &Value) -> Result<Self> {
        let parsed = match (key.kind(), value) {
            (EntitlementKind::Flag, Value::Bool(b)) => Some(EntitlementValue::Flag(*b)),
            (EntitlementKind::Limit, Value::Null) => Some(EntitlementValue::Limit(None)),
            (EntitlementKind::Limit, Value::Number(n)) => n.as_u64().map(|n| EntitlementValue::Limit(Some(n))),
            _ => None,
        };
        parsed.ok_or_else(|| {
            let expected = match key.kind() {
                EntitlementKind::Flag => "true or false",
                EntitlementKind::Limit => "a non-negative whole number or null (unlimited)",
            };
            ApiError::validation(format!("Entitlement '{key}' must be {expected}"))
        })
    }

    pub fn to_json(self) -> Value {
        match self {
            EntitlementValue::Flag(b) => Value::Bool(b),
            EntitlementValue::Limit(None) => Value::Null,
            EntitlementValue::Limit(Some(n)) => Value::from(n),
        }
    }

    /// Off for a flag, zero for a limit.
    pub fn most_restrictive(key: EntitlementKey) -> Self {
        match key.kind() {
            EntitlementKind::Flag => EntitlementValue::Flag(false),
            EntitlementKind::Limit => EntitlementValue::Limit(Some(0)),
        }
    }
}

impl Serialize for EntitlementValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        self.to_json().serialize(serializer)
    }
}

/// Parse a map of raw JSON values, rejecting unknown keys and wrong kinds.
pub fn parse_entitlements(raw: &BTreeMap<String, Value>) -> Result<BTreeMap<EntitlementKey, EntitlementValue>> {
    raw.iter()
        .map(|(k, v)| {
            let key: EntitlementKey = k.parse()?;
            Ok((key, EntitlementValue::from_json(key, v)?))
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BillingInterval {
    Month,
    Year,
}

impl BillingInterval {
    pub fn as_str(&self) -> &'static str {
        match self {
            BillingInterval::Month => "month",
            BillingInterval::Year => "year",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "month" => Ok(BillingInterval::Month),
            "year" => Ok(BillingInterval::Year),
            _ => Err(ApiError::validation(format!("Unknown billing interval '{s}'"))),
        }
    }
}

/// A display price. Nothing is charged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanPrice {
    pub amount_cents: i64,
    pub currency: String,
    pub interval: BillingInterval,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub id: Uuid,
    pub key: String,
    pub name: String,
    pub price: Option<PlanPrice>,
    pub is_default: bool,
    pub entitlements: BTreeMap<EntitlementKey, EntitlementValue>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A per-user override of one key.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntitlementGrant {
    pub user_id: String,
    pub key: EntitlementKey,
    pub value: EntitlementValue,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
}

/// What one owner is entitled to after grants, with every key present.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entitlements {
    pub plan_key: String,
    pub values: BTreeMap<EntitlementKey, EntitlementValue>,
}

impl Entitlements {
    /// Grants replace the plan's value; missing keys take the most restrictive value.
    pub fn resolve(
        plan_key: impl Into<String>,
        plan_values: &BTreeMap<EntitlementKey, EntitlementValue>,
        grants: &BTreeMap<EntitlementKey, EntitlementValue>,
    ) -> Self {
        let values = EntitlementKey::ALL
            .into_iter()
            .map(|key| {
                let value = grants
                    .get(&key)
                    .or_else(|| plan_values.get(&key))
                    .copied()
                    // A stored value of the wrong kind is treated as missing.
                    .filter(|v| kind_matches(key, *v))
                    .unwrap_or_else(|| EntitlementValue::most_restrictive(key));
                (key, value)
            })
            .collect();
        Self { plan_key: plan_key.into(), values }
    }

    pub fn value(&self, key: EntitlementKey) -> EntitlementValue {
        self.values.get(&key).copied().unwrap_or_else(|| EntitlementValue::most_restrictive(key))
    }

    /// Whether a flag key is on. A limit key counts as on unless it is zero.
    pub fn enabled(&self, key: EntitlementKey) -> bool {
        match self.value(key) {
            EntitlementValue::Flag(b) => b,
            EntitlementValue::Limit(l) => l != Some(0),
        }
    }

    /// The limit for a key; `None` means unlimited. A flag maps to 0 or unlimited.
    pub fn limit(&self, key: EntitlementKey) -> Option<u64> {
        match self.value(key) {
            EntitlementValue::Limit(l) => l,
            EntitlementValue::Flag(true) => None,
            EntitlementValue::Flag(false) => Some(0),
        }
    }

    /// Whether one more resource fits when `usage` already exist.
    pub fn allows_one_more(&self, key: EntitlementKey, usage: u64) -> bool {
        self.limit(key).is_none_or(|limit| usage < limit)
    }
}

/// How many resources of one kind count toward a limit, and how many of
/// those the plan suspends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct ResourceUsage {
    pub used: u64,
    pub suspended: u64,
}

fn kind_matches(key: EntitlementKey, value: EntitlementValue) -> bool {
    matches!(
        (key.kind(), value),
        (EntitlementKind::Flag, EntitlementValue::Flag(_)) | (EntitlementKind::Limit, EntitlementValue::Limit(_))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn values(pairs: &[(EntitlementKey, EntitlementValue)]) -> BTreeMap<EntitlementKey, EntitlementValue> {
        pairs.iter().copied().collect()
    }

    #[test]
    fn keys_round_trip_through_strings() {
        for key in EntitlementKey::ALL {
            assert_eq!(key.as_str().parse::<EntitlementKey>().unwrap(), key);
            assert_eq!(serde_json::to_value(key).unwrap(), json!(key.as_str()));
        }
    }

    #[test]
    fn unknown_key_is_named() {
        let err = "links_per_month".parse::<EntitlementKey>().unwrap_err();
        assert!(err.message.contains("links_per_month"));
    }

    #[test]
    fn values_parse_by_kind() {
        use EntitlementKey::*;
        assert_eq!(EntitlementValue::from_json(Conversions, &json!(true)).unwrap(), EntitlementValue::Flag(true));
        assert_eq!(EntitlementValue::from_json(CustomDomains, &json!(3)).unwrap(), EntitlementValue::Limit(Some(3)));
        assert_eq!(EntitlementValue::from_json(CustomDomains, &json!(null)).unwrap(), EntitlementValue::Limit(None));
        assert_eq!(EntitlementValue::from_json(Routes, &json!(50)).unwrap(), EntitlementValue::Limit(Some(50)));
        assert_eq!(EntitlementValue::from_json(MonthlyClicks, &json!(null)).unwrap(), EntitlementValue::Limit(None));
    }

    #[test]
    fn wrong_kind_is_rejected_and_named() {
        use EntitlementKey::*;
        for (key, value) in [
            (Conversions, json!(3)),
            (CustomDomains, json!(true)),
            (Workspaces, json!(-1)),
            (Workspaces, json!(1.5)),
            (Routes, json!(false)),
            (MonthlyClicks, json!("10")),
        ] {
            let err = EntitlementValue::from_json(key, &value).unwrap_err();
            assert!(err.message.contains(key.as_str()), "{key}: {}", err.message);
        }
    }

    #[test]
    fn parse_entitlements_rejects_unknown_keys() {
        let raw = BTreeMap::from([("conversions".to_string(), json!(true)), ("nope".to_string(), json!(1))]);
        assert!(parse_entitlements(&raw).unwrap_err().message.contains("nope"));
    }

    #[test]
    fn values_serialize_as_plain_json() {
        assert_eq!(serde_json::to_value(EntitlementValue::Flag(true)).unwrap(), json!(true));
        assert_eq!(serde_json::to_value(EntitlementValue::Limit(None)).unwrap(), json!(null));
        assert_eq!(serde_json::to_value(EntitlementValue::Limit(Some(2))).unwrap(), json!(2));
    }

    #[test]
    fn missing_keys_take_most_restrictive_value() {
        let e = Entitlements::resolve("free", &BTreeMap::new(), &BTreeMap::new());
        assert!(!e.enabled(EntitlementKey::Conversions));
        assert_eq!(e.limit(EntitlementKey::CustomDomains), Some(0));
        assert_eq!(e.values.len(), EntitlementKey::ALL.len());
    }

    #[test]
    fn grant_replaces_plan_value_either_way() {
        use EntitlementKey::*;
        let plan = values(&[(Conversions, EntitlementValue::Flag(true)), (CustomDomains, EntitlementValue::Limit(Some(3)))]);
        let grants = values(&[(Conversions, EntitlementValue::Flag(false)), (CustomDomains, EntitlementValue::Limit(Some(10)))]);
        let e = Entitlements::resolve("pro", &plan, &grants);
        assert!(!e.enabled(Conversions));
        assert_eq!(e.limit(CustomDomains), Some(10));
    }

    #[test]
    fn stored_value_of_wrong_kind_counts_as_missing() {
        use EntitlementKey::*;
        let plan = values(&[(Conversions, EntitlementValue::Limit(Some(5)))]);
        assert!(!Entitlements::resolve("x", &plan, &BTreeMap::new()).enabled(Conversions));
    }

    #[test]
    fn allows_one_more_respects_limits() {
        use EntitlementKey::*;
        let plan = values(&[(CustomDomains, EntitlementValue::Limit(Some(1))), (Workspaces, EntitlementValue::Limit(None))]);
        let e = Entitlements::resolve("x", &plan, &BTreeMap::new());
        assert!(e.allows_one_more(CustomDomains, 0));
        assert!(!e.allows_one_more(CustomDomains, 1));
        assert!(e.allows_one_more(Workspaces, 1_000_000));
        assert!(!e.allows_one_more(WorkspaceMembers, 0));
    }
}
