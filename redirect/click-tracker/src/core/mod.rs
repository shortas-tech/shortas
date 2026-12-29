use std::collections::HashMap;
use std::net::IpAddr;

use chrono::DateTime;
use chrono::Utc;
use serde::{Deserialize, Serialize};

pub mod aggs;
pub mod in_app;
pub mod location;
pub mod pipe;
pub mod session;
pub mod tracking_pipe;
pub mod user_agent;
pub mod user_settings;

use session::Session;
use ulid::Ulid;
pub use user_agent::UserAgentDetector;
pub use user_settings::UserSettingsCache;
pub use user_settings::UserSettingsManager;
pub use user_settings::UserSettingsStore;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub enum ActiveStatus {
    #[default]
    Active,
    Blocked,
}
#[derive(Clone, Debug, Serialize, Deserialize, Eq, Hash, PartialEq)]
pub struct Country {
    pub iso_code: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, Eq, Hash, PartialEq)]
pub struct Location {
    pub country: Option<Country>,
    /// The city's English name.
    pub city: Option<String>,
}

pub const SKIP_TRACKING: &'static str = "tracking";

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct UserSettings {
    pub user_id: String,
    pub user_email: String,
    pub api_key: Option<String>,
    #[serde(default)]
    pub active_status: ActiveStatus,
    #[serde(default)]
    pub debug: bool,
    #[serde(default)]
    pub overflow: bool,
    #[serde(default)]
    pub skip: Vec<String>,
    #[serde(default)]
    pub allowed_request_params: Vec<String>,
    #[serde(default)]
    pub allowed_destination_params: Vec<String>,
}

impl UserSettings {
    pub fn new(
        user_id: String,
        user_email: String,
        api_key: Option<String>,
        active_status: ActiveStatus,
        debug: bool,
        overflow: bool,
        skip: Vec<String>,
        allowed_request_params: Vec<String>,
        allowed_destination_params: Vec<String>,
    ) -> Self {
        Self {
            user_id,
            user_email,
            api_key,
            active_status,
            debug,
            overflow,
            skip,
            allowed_request_params,
            allowed_destination_params,
        }
    }
}

/// Describes the `Family` as well as the `Major`, `Minor`, `Patch`, and
/// `PatchMinor` versions of an `OS`
#[derive(Clone, Debug, Serialize, Deserialize, Eq, Hash, PartialEq)]
pub struct OS {
    pub family: String,
    pub major: Option<String>,
    pub minor: Option<String>,
    pub patch: Option<String>,
    pub patch_minor: Option<String>,
}

impl Default for OS {
    fn default() -> Self {
        Self {
            family: String::from("Other"),
            major: None,
            minor: None,
            patch: None,
            patch_minor: None,
        }
    }
}

/// Describes the `Family` as well as the `Major`, `Minor`, and `Patch` versions
/// of a `UserAgent` client
#[derive(Clone, Debug, Deserialize, Serialize, Eq, Hash, PartialEq)]
pub struct UserAgent {
    pub family: String,
    pub major: Option<String>,
    pub minor: Option<String>,
    pub patch: Option<String>,
}

impl Default for UserAgent {
    fn default() -> Self {
        Self {
            family: String::from("Other"),
            major: None,
            minor: None,
            patch: None,
        }
    }
}

/// Describes the `Family`, `Brand` and `Model` of a `Device`
#[derive(Clone, Debug, Serialize, Deserialize, Eq, Hash, PartialEq)]
pub struct Device {
    pub family: String,
    pub brand: Option<String>,
    pub model: Option<String>,
}

impl Default for Device {
    fn default() -> Self {
        Self {
            family: String::from("Other"),
            brand: None,
            model: None,
        }
    }
}

/// Houses the `Device`, `OS`, and `UserAgent` structs, which each get parsed
/// out from a user agent string by a `UserAgentParser`.
#[derive(Clone, Debug, Serialize, Deserialize, Eq, Hash, PartialEq)]
pub struct Client {
    pub device: Device,
    pub os: OS,
    pub user_agent: UserAgent,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Click {
    pub dest: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub click: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum HitData {
    Click(Click),
    Event(Event),
}

/// Trace span data from click-router
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct TraceSpan {
    pub name: String,
    pub start_ms: f64,
    pub duration_ms: f64,
}

/// Debug trace data from click-router (only present when allow_debug=true)
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct HitTrace {
    pub trace_id: String,
    pub spans: Vec<TraceSpan>,
    pub total_ms: f64,
    pub router_exit_utc: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HitRoute {
    pub id: Option<String>,
    pub owner_id: Option<String>,
    pub creator_id: Option<String>,
    pub workspace_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hit {
    pub id: String,
    pub data: HitData,
    pub route: Option<HitRoute>,
    pub user_agent: Option<String>,
    pub ip: Option<IpAddr>,
    pub utc: DateTime<Utc>,
    /// Whether the destination got this click's ID
    #[serde(default)]
    pub trackable: bool,
    /// Host of the referring page; "" for direct. `None` from a router that
    /// does not record it yet, so the click is stored as not recorded.
    #[serde(default)]
    pub referrer_host: Option<String>,
    /// Target route id of the matched conditional rule, "_default" when none
    /// matched, "" for routes without rules. `None` as for `referrer_host`.
    #[serde(default)]
    pub variant: Option<String>,
    /// Debug trace data from click-router (only present when allow_debug=true)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace: Option<HitTrace>,
}

#[derive(Clone, Debug)]
pub enum TrackingPipeData {
    Bool(bool),
    Number(f64),
    String(&'static str),
}

impl TrackingPipeData {
    pub fn is_bool(&self, value: bool) -> bool {
        if let TrackingPipeData::Bool(bool_value) = &self {
            return *bool_value == value;
        }

        false
    }

    pub fn is_string(&self, value: &str) -> bool {
        if let TrackingPipeData::String(str_value) = &self {
            return value.eq_ignore_ascii_case(str_value);
        }

        false
    }

    pub fn is_num(&self, value: f64) -> bool {
        if let TrackingPipeData::Number(num_value) = &self {
            return *num_value == value;
        }

        false
    }
}

#[derive(Debug)]
pub struct TrackingError {
    pub utc: DateTime<Utc>,
    pub tries: u16,
    pub error: String,
    pub stack_trace: String,
}

#[derive(Debug)]
pub enum TrackingState {
    Ok,
    Error(TrackingError),
}

#[derive(Debug)]
pub struct TrackingPipeContext {
    pub id: String,
    pub hit: Hit,
    pub data: Option<HashMap<&'static str, TrackingPipeData>>,
    pub client_os: Option<OS>,
    pub client_ua: Option<UserAgent>,
    pub client_device: Option<Device>,
    pub client_location: Option<Location>,
    pub spider: bool,
    pub session: Option<Session>,
    /// What is published for the click.
    pub message: Option<Vec<u8>>,
    pub state: TrackingState,
}

impl TrackingPipeContext {
    pub fn new(hit: Hit) -> Self {
        Self {
            id: Ulid::generate().to_string(),
            hit,
            data: None,  // Lazy initialization - only create HashMap if needed
            client_os: None,
            client_ua: None,
            client_device: None,
            client_location: None,
            session: None,
            message: None,
            state: TrackingState::Ok,
            spider: false,
        }
    }
}

impl TrackingPipeContext {
    pub fn is_data_true(&self, bool_key: &'static str) -> bool {
        if let Some(data) = &self.data {
            if let Some(i) = data.get(&bool_key) {
                return i.is_bool(true);
            }
        }
        false
    }

    ///
    /// Adds a bool value to the context's data
    ///
    pub fn add_bool(&mut self, bool_key: &'static str, value: bool) {
        let data = self.data.get_or_insert_with(HashMap::new);
        let _ = &data.insert(bool_key, TrackingPipeData::Bool(value));
    }

    ///
    /// Adds a string value to the context's data
    ///
    pub fn add_string(&mut self, bool_key: &'static str, value: &'static str) {
        let data = self.data.get_or_insert_with(HashMap::new);
        let _ = &data.insert(bool_key, TrackingPipeData::String(value));
    }

    ///
    /// Adds a num value to the context's data
    ///
    pub fn add_num(&mut self, bool_key: &'static str, value: f64) {
        let data = self.data.get_or_insert_with(HashMap::new);
        let _ = &data.insert(bool_key, TrackingPipeData::Number(value));
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct ClickStreamItem {
    pub id: String,
    pub owner_id: Option<String>,
    pub creator_id: Option<String>,
    pub route_id: Option<String>,
    pub workspace_id: Option<String>,
    pub created: DateTime<Utc>,
    pub dest: Option<String>,
    pub ip: Option<String>,
    pub continent: Option<String>,
    pub country: Option<String>,
    pub location: Option<String>,
    pub os_family: Option<String>,
    pub os_version: Option<String>,
    pub user_agent_family: Option<String>,
    pub user_agent_version: Option<String>,
    pub device_brand: Option<String>,
    pub device_family: Option<String>,
    pub device_model: Option<String>,
    pub session_first: Option<DateTime<Utc>>,
    pub session_clicks: Option<u128>,
    pub is_unique: bool,
    pub is_bot: bool,
    #[serde(default)]
    pub is_trackable: bool,
    /// `None` when the field was not recorded; see `Hit`.
    #[serde(default)]
    pub referrer_host: Option<String>,
    /// App slug of an in-app browser, "" for an ordinary browser.
    #[serde(default)]
    pub in_app: Option<String>,
    #[serde(default)]
    pub variant: Option<String>,
    /// Debug trace data from click-router (only present when allow_debug=true)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace: Option<HitTrace>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_context() -> TrackingPipeContext {
        TrackingPipeContext::new(Hit {
            id: "hit-1".to_string(),
            data: HitData::Click(Click { dest: None }),
            route: None,
            user_agent: None,
            ip: None,
            utc: Utc::now(),
            trackable: false,
            referrer_host: None,
            variant: None,
            trace: None,
        })
    }

    #[test]
    fn test_tracking_pipe_data_is_bool() {
        let data = TrackingPipeData::Bool(true);
        assert!(data.is_bool(true));
        assert!(!data.is_bool(false));
        assert!(!data.is_string("true"));
        assert!(!data.is_num(1.0));
    }

    #[test]
    fn test_tracking_pipe_data_is_string_is_case_insensitive() {
        let data = TrackingPipeData::String("Skip");
        assert!(data.is_string("skip"));
        assert!(data.is_string("SKIP"));
        assert!(!data.is_string("other"));
    }

    #[test]
    fn test_tracking_pipe_data_is_num() {
        let data = TrackingPipeData::Number(3.5);
        assert!(data.is_num(3.5));
        assert!(!data.is_num(1.0));
    }

    #[test]
    fn test_is_data_true_defaults_to_false_when_missing() {
        let context = new_context();
        assert!(!context.is_data_true("tracking"));
    }

    #[test]
    fn test_add_bool_and_is_data_true() {
        let mut context = new_context();
        context.add_bool(SKIP_TRACKING, true);
        assert!(context.is_data_true(SKIP_TRACKING));

        context.add_bool(SKIP_TRACKING, false);
        assert!(!context.is_data_true(SKIP_TRACKING));
    }

    #[test]
    fn test_is_data_true_returns_false_for_non_bool_value() {
        let mut context = new_context();
        context.add_string("tracking", "yes");
        assert!(!context.is_data_true("tracking"));
    }

    #[test]
    fn test_add_string_and_add_num_store_distinct_keys() {
        let mut context = new_context();
        context.add_string("source", "newsletter");
        context.add_num("score", 42.0);

        let data = context.data.as_ref().unwrap();
        assert!(data.get("source").unwrap().is_string("newsletter"));
        assert!(data.get("score").unwrap().is_num(42.0));
    }

    #[test]
    fn test_os_ua_device_defaults_are_other() {
        assert_eq!(OS::default().family, "Other");
        assert_eq!(UserAgent::default().family, "Other");
        assert_eq!(Device::default().family, "Other");
    }

    #[test]
    fn test_tracking_pipe_context_new_generates_ulid_and_ok_state() {
        let context = new_context();
        assert!(!context.id.is_empty());
        assert!(matches!(context.state, TrackingState::Ok));
        assert!(context.data.is_none(), "data should be lazily initialized");
        assert!(!context.spider);
    }

    #[test]
    fn hits_without_trackable_still_parse() {
        let old = r#"{"id":"1_2","data":{"Click":{"dest":"https://a.com"}},"route":null,
            "user_agent":null,"ip":null,"utc":"2026-01-01T00:00:00Z"}"#;
        assert!(!serde_json::from_str::<Hit>(old).unwrap().trackable);

        let new = old.replacen('{', r#"{"trackable":true,"#, 1);
        assert!(serde_json::from_str::<Hit>(&new).unwrap().trackable);
    }

    #[test]
    fn hits_from_an_old_router_leave_source_and_variant_unrecorded() {
        let old = r#"{"id":"1_2","data":{"Click":{"dest":"https://a.com"}},"route":null,
            "user_agent":null,"ip":null,"utc":"2026-01-01T00:00:00Z"}"#;
        let hit = serde_json::from_str::<Hit>(old).unwrap();
        assert_eq!(hit.referrer_host, None);
        assert_eq!(hit.variant, None);

        let new = old.replacen('{', r#"{"referrer_host":"","variant":"r-b","#, 1);
        let hit = serde_json::from_str::<Hit>(&new).unwrap();
        assert_eq!(hit.referrer_host.as_deref(), Some(""));
        assert_eq!(hit.variant.as_deref(), Some("r-b"));
    }
}
