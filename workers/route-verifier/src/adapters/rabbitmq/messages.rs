use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::adapters::safe_browsing::{Finding, SafeBrowsingResult};
use crate::model::RouteToVerify;

/// The result of a completed safety check, published to RabbitMQ. Sent for
/// passed checks too: the management API decides whether they matter, because
/// only it knows which routes are blocked there.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteStatusChangedMessage {
    pub route_id: String,
    pub link: String,
    pub owner_id: Option<String>,
    pub workspace_id: Option<String>,
    pub previous_status: String,
    /// `Blocked` when a threat was found, `Safe` when none was.
    pub new_status: String,
    pub blocked_reason: Option<String>,
    /// The first finding; `findings` has them all.
    pub threat_type: Option<String>,
    pub threat_url: Option<String>,
    pub findings: BTreeSet<Finding>,
    pub checked_at: i64,
    pub next_check_at: Option<i64>,
}

impl RouteStatusChangedMessage {
    pub fn new(
        route: &RouteToVerify,
        result: &SafeBrowsingResult,
        checked_at: DateTime<Utc>,
        next_check_at: DateTime<Utc>,
    ) -> Self {
        let first = result.findings.first();
        Self {
            route_id: route.id.clone(),
            link: route.link.clone(),
            owner_id: route.owner_id.clone(),
            workspace_id: route.workspace_id.clone(),
            previous_status: route.status.clone(),
            new_status: if result.is_safe() { "Safe" } else { "Blocked" }.to_string(),
            blocked_reason: first.map(|f| format!("Safe Browsing: {}", f.threat)),
            threat_type: first.map(|f| f.threat.clone()),
            threat_url: first.map(|f| f.url.clone()),
            findings: result.findings.clone(),
            checked_at: checked_at.timestamp_millis(),
            next_check_at: Some(next_check_at.timestamp_millis()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(findings: &[(&str, &str)]) -> serde_json::Value {
        let route = RouteToVerify::new("r1".into(), "example.com/abc".into(), vec![], Some("o1".into()), None);
        let findings = findings.iter().map(|(url, threat)| Finding { url: url.to_string(), threat: threat.to_string() });
        let at = |ms| DateTime::from_timestamp_millis(ms).unwrap();
        let result = SafeBrowsingResult { findings: findings.collect() };
        let message = RouteStatusChangedMessage::new(&route, &result, at(1709913600000), at(1709917200000));
        serde_json::to_value(message).unwrap()
    }

    /// The example in the README.
    #[test]
    fn an_unsafe_result_lists_every_finding() {
        let expected = json!({
            "route_id": "r1", "link": "example.com/abc", "owner_id": "o1", "workspace_id": null,
            "previous_status": "Active", "new_status": "Blocked",
            "blocked_reason": "Safe Browsing: MALWARE",
            "threat_type": "MALWARE", "threat_url": "https://a.example/x",
            "findings": [
                { "url": "https://a.example/x", "threat": "MALWARE" },
                { "url": "https://b.example/y", "threat": "SOCIAL_ENGINEERING" }
            ],
            "checked_at": 1709913600000_i64, "next_check_at": 1709917200000_i64
        });
        let two = [("https://b.example/y", "SOCIAL_ENGINEERING"), ("https://a.example/x", "MALWARE")];
        assert_eq!(message(&two), expected);
        assert_eq!(message(&two[1..])["findings"], json!([{ "url": "https://a.example/x", "threat": "MALWARE" }]));
    }

    #[test]
    fn a_passed_check_is_safe_without_findings() {
        let message = message(&[]);
        assert_eq!(message["new_status"], "Safe");
        assert_eq!(message["findings"], json!([]));
        for field in ["blocked_reason", "threat_type", "threat_url"] {
            assert_eq!(message[field], serde_json::Value::Null, "{field}");
        }
    }
}
