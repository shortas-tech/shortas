use chrono::DateTime;
use chrono::Utc;

pub mod metrics;

use serde::Deserialize;
use serde::Serialize;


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

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct ClickStreamItem {
    pub id: String,
    pub owner_id: String,
    pub creator_id: String,
    pub route_id: String,
    pub workspace_id: String,
    pub created: DateTime<Utc>,
    pub dest: String,
    pub ip: String,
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
    /// Host of the referring page, "" for direct. `None` when the services
    /// before this one did not record it: stored as not recorded.
    #[serde(default)]
    pub referrer_host: Option<String>,
    /// App slug of an in-app browser, "" for an ordinary browser.
    #[serde(default)]
    pub in_app: Option<String>,
    /// Target route id of the matched conditional rule, "_default" when none
    /// matched, "" for routes without rules.
    #[serde(default)]
    pub variant: Option<String>,
    /// Debug trace data from click-router (only present when allow_debug=true)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace: Option<HitTrace>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_without_is_trackable_still_parse() {
        let mut item = serde_json::to_value(ClickStreamItem {
            is_trackable: true,
            ..Default::default()
        })
        .unwrap();
        assert!(serde_json::from_value::<ClickStreamItem>(item.clone()).unwrap().is_trackable);

        item.as_object_mut().unwrap().remove("is_trackable");
        assert!(!serde_json::from_value::<ClickStreamItem>(item).unwrap().is_trackable);
    }

    #[test]
    fn items_without_source_or_variant_still_parse() {
        let mut item = serde_json::to_value(ClickStreamItem {
            referrer_host: Some(String::new()),
            in_app: Some("instagram".into()),
            variant: Some("_default".into()),
            ..Default::default()
        })
        .unwrap();
        let parsed = serde_json::from_value::<ClickStreamItem>(item.clone()).unwrap();
        assert_eq!(parsed.referrer_host.as_deref(), Some(""));
        assert_eq!(parsed.in_app.as_deref(), Some("instagram"));
        assert_eq!(parsed.variant.as_deref(), Some("_default"));

        for field in ["referrer_host", "in_app", "variant"] {
            item.as_object_mut().unwrap().remove(field);
        }
        let parsed = serde_json::from_value::<ClickStreamItem>(item).unwrap();
        assert_eq!((parsed.referrer_host, parsed.in_app, parsed.variant), (None, None, None));
    }
}
