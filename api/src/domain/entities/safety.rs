//! What safety checks find on a route, and administrators' decisions on it.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use salvo::oapi::ToSchema;
use serde::{Deserialize, Serialize};

/// A threat found at one of a route's destinations.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema)]
pub struct Finding {
    pub url: String,
    /// The threat type, such as `MALWARE`.
    pub threat: String,
}

/// Findings, each once.
pub type Findings = BTreeSet<Finding>;

/// Whether a decision on `decided` also settles `found`. Nothing found (a
/// threat that wasn't named) is never settled.
pub fn covers(decided: &Findings, found: &Findings) -> bool {
    !found.is_empty() && found.is_subset(decided)
}

/// An administrator's decision on a safety block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SafetyDecision {
    /// The block stays.
    Kept,
    /// The route is unblocked although it is flagged.
    Allowed,
}

impl SafetyDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Kept => "kept",
            Self::Allowed => "allowed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Kept, Self::Allowed].into_iter().find(|d| d.as_str() == value)
    }
}

/// What a completed safety check of a route found.
#[derive(Debug, Clone, PartialEq)]
pub enum SafetyVerdict {
    /// No threat at any destination.
    Safe,
    Unsafe {
        /// Stored next to the route's status, such as `Safe Browsing: MALWARE`.
        reason: String,
        findings: Findings,
        /// The findings name every threat, at addresses as they are on the
        /// route. Not so for an older route-verifier, which names at most one.
        complete: bool,
    },
}

/// A completed safety check.
#[derive(Debug, Clone, PartialEq)]
pub struct SafetyCheck {
    pub checked_at: DateTime<Utc>,
    pub verdict: SafetyVerdict,
}

/// The evidence for a safety block or an approval, and the decision on it.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RouteSafety {
    /// Every flagged address with its threat types. When `clearedAt` is set,
    /// what was flagged before. Empty when it isn't known.
    #[salvo(schema(value_type = Vec<Finding>))]
    pub findings: Findings,
    pub flagged_since: Option<DateTime<Utc>>,
    pub last_checked_at: Option<DateTime<Utc>>,
    /// The first of the checks since which nothing is flagged any more.
    pub cleared_at: Option<DateTime<Utc>>,
    /// Since when the block waits for a decision; absent when it doesn't.
    pub waiting_since: Option<DateTime<Utc>>,
    pub decision: Option<SafetyDecision>,
    /// What the decision covers.
    #[salvo(schema(value_type = Vec<Finding>))]
    pub decided_findings: Findings,
    pub decided_by: Option<String>,
    /// Email of the administrator who decided, if still a user.
    pub decided_by_email: Option<String>,
    pub decided_at: Option<DateTime<Utc>>,
    pub decision_reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn findings(of: &[(&str, &str)]) -> Findings {
        of.iter().map(|(url, threat)| Finding { url: url.to_string(), threat: threat.to_string() }).collect()
    }

    #[test]
    fn a_decision_covers_only_what_it_was_made_on() {
        let decided = findings(&[("https://a", "MALWARE"), ("https://b", "UNWANTED_SOFTWARE")]);
        for (found, covered) in [
            (vec![("https://b", "UNWANTED_SOFTWARE"), ("https://a", "MALWARE")], true),
            (vec![("https://a", "MALWARE")], true),
            (vec![("https://a", "MALWARE"), ("https://c", "MALWARE")], false),
            (vec![("https://c", "MALWARE")], false),
            (vec![("https://b", "MALWARE")], false),
            (vec![], false),
        ] {
            assert_eq!(covers(&decided, &findings(&found)), covered, "{found:?}");
        }
        assert!(!covers(&findings(&[]), &findings(&[])), "an unnamed threat is never covered");
    }

    #[test]
    fn decisions_round_trip() {
        for d in [SafetyDecision::Kept, SafetyDecision::Allowed] {
            assert_eq!(SafetyDecision::parse(d.as_str()), Some(d));
            assert_eq!(serde_json::to_value(d).unwrap(), d.as_str());
        }
    }
}
