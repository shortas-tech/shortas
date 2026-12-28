//! Conditional rules on a link, as the MCP tools and the public API take and
//! show them.
//!
//! A rule sends the clicks that match it to its own destination. Rules are
//! checked in order and the first match wins; a click that matches no rule goes
//! to the link's own destination.
//!
//! Tools never take the router's condition expressions directly. Those have
//! traps an agent would fall into: a share of clicks is `rnd: { lt: 30 }`, days
//! of the week are numbers, and nested `and`/`or` are accepted but ignored by
//! the click router. A [`LinkRule`] lists plain criteria that must all match,
//! and is translated here into exactly the expression the router evaluates that
//! way.

use chrono::NaiveDate;
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::domain::entities::{
    ApiError, Condition, ConditionalRouting, DateCondition, DefaultOperator, NumericCondition, RoutingPolicy, StringCondition,
};

/// Most rules on one link.
pub const MAX_RULES: usize = 20;
/// Most values in one criterion's list.
const MAX_VALUES: usize = 100;
/// How the router stores dates.
const ROUTER_DATE: &str = "%Y%m%d";

/// A day of the week, in UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Weekday {
    Sunday,
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
}

impl Weekday {
    const ALL: [Weekday; 7] = [
        Weekday::Sunday,
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
    ];

    /// The router's number: Sunday is 0.
    fn number(self) -> i32 {
        Self::ALL.iter().position(|d| *d == self).unwrap() as i32
    }

    fn from_number(n: i32) -> Option<Self> {
        usize::try_from(n).ok().and_then(|i| Self::ALL.get(i).copied())
    }
}

/// One conditional rule. Give at least one criterion besides the destination.
/// The rule matches a click only when every criterion given matches; within a
/// criterion's list, any one value is enough.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LinkRule {
    /// Where matching clicks go: an absolute http(s) URL.
    pub destination: String,
    /// Visitor countries as ISO 3166-1 alpha-2 codes, e.g. ["US", "GB", "DE"] ("GB", not "UK").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub countries: Option<Vec<String>>,
    /// The visitor's preferred browser language as ISO 639-1 codes, e.g. ["en", "de"].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<String>>,
    /// Operating systems, e.g. "iOS", "Android", "Windows", "macOS", "Linux", "ChromeOS", ignoring case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operating_systems: Option<Vec<String>>,
    /// Browsers, ignoring case. "Chrome", "Safari", "Firefox", "Edge" and "Opera" match on phones, tablets and
    /// computers; "Chrome Mobile" and "Mobile Safari" only their mobile versions. Any other browser is matched by
    /// its detected name, e.g. "Samsung Internet".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browsers: Option<Vec<String>>,
    /// Kinds of device: "Desktop", "Mobile" or "Tablet"; or device models as detected, e.g. "iPhone", "iPad",
    /// "Mac". Ignoring case. get_link_stats lists the models a link's visitors use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub devices: Option<Vec<String>>,
    /// Days of the week, in UTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days_of_week: Option<Vec<Weekday>>,
    /// Days of the month, 1 to 31, in UTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days_of_month: Option<Vec<u8>>,
    /// Specific dates, YYYY-MM-DD, in UTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dates: Option<Vec<String>>,
    /// Send only this share, 1 to 99 percent, of the clicks that reach this rule and match its other criteria.
    /// Rules are checked in order, so for a 30/30/40 split use 30 on the first rule and 43 on the second
    /// (30 of the remaining 70), and let the rest fall through to the link's destination.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<u8>,
}

fn invalid(index: usize, message: impl std::fmt::Display) -> ApiError {
    ApiError::validation(format!("Rule {index}: {message}"))
}

/// Trims, drops empty values and checks the size of one criterion's list.
fn values(index: usize, what: &str, list: &Option<Vec<String>>) -> Result<Option<Vec<String>>, ApiError> {
    let Some(list) = list else { return Ok(None) };
    let list: Vec<String> = list.iter().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
    if list.is_empty() {
        return Err(invalid(index, format!("{what} is empty; leave it out instead")));
    }
    if list.len() > MAX_VALUES {
        return Err(invalid(index, format!("{what} has more than {MAX_VALUES} values")));
    }
    Ok(Some(list))
}

fn codes(index: usize, what: &str, list: &Option<Vec<String>>, upper: bool) -> Result<Option<Vec<String>>, ApiError> {
    let Some(list) = values(index, what, list)? else { return Ok(None) };
    list.into_iter()
        .map(|v| {
            if v.len() == 2 && v.chars().all(|c| c.is_ascii_alphabetic()) {
                Ok(if upper { v.to_ascii_uppercase() } else { v.to_ascii_lowercase() })
            } else {
                Err(invalid(index, format!("'{v}' in {what} is not a two-letter code")))
            }
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

impl LinkRule {
    /// Checks the rule and turns it into what the router evaluates. `index` is
    /// the rule's position, for error messages and its key.
    pub fn to_routing(&self, index: usize, check_destination: impl Fn(&str) -> Result<String, ApiError>) -> Result<ConditionalRouting, ApiError> {
        let destination = check_destination(&self.destination).map_err(|e| invalid(index, e.message))?;
        let in_list = |v: Vec<String>| StringCondition::In(v);
        let mut condition = Condition {
            // Every criterion given must match.
            default_operator: Some(DefaultOperator::And),
            country: codes(index, "countries", &self.countries, true)?.map(in_list),
            lang: codes(index, "languages", &self.languages, false)?.map(in_list),
            os: values(index, "operating_systems", &self.operating_systems)?.map(in_list),
            ua: values(index, "browsers", &self.browsers)?.map(in_list),
            device: values(index, "devices", &self.devices)?.map(in_list),
            ..Default::default()
        };
        if let Some(days) = &self.days_of_week {
            if days.is_empty() {
                return Err(invalid(index, "days_of_week is empty; leave it out instead"));
            }
            condition.day_of_week = Some(NumericCondition::In(days.iter().map(|d| d.number()).collect()));
        }
        if let Some(days) = &self.days_of_month {
            if days.is_empty() || days.iter().any(|d| !(1..=31).contains(d)) {
                return Err(invalid(index, "days_of_month must list days from 1 to 31"));
            }
            condition.day_of_month = Some(NumericCondition::In(days.iter().map(|d| i32::from(*d)).collect()));
        }
        if let Some(dates) = values(index, "dates", &self.dates)? {
            let dates = dates
                .iter()
                .map(|d| {
                    NaiveDate::parse_from_str(d, "%Y-%m-%d")
                        .map(|d| d.format(ROUTER_DATE).to_string())
                        .map_err(|_| invalid(index, format!("'{d}' in dates is not a YYYY-MM-DD date")))
                })
                .collect::<Result<Vec<_>, _>>()?;
            condition.date = Some(DateCondition::In(dates));
        }
        if let Some(percent) = self.percent {
            if !(1..=99).contains(&percent) {
                return Err(invalid(index, "percent must be from 1 to 99"));
            }
            // The router draws 0 to 99, so below n is n percent.
            condition.rnd = Some(NumericCondition::Lt(i32::from(percent)));
        }
        if criteria_count(&condition) == 0 {
            return Err(invalid(
                index,
                "give at least one criterion (countries, languages, operating_systems, browsers, devices, \
                 days_of_week, days_of_month, dates or percent)",
            ));
        }
        Ok(ConditionalRouting { key: format!("cond-{index}"), condition, dest: Some(destination) })
    }

    /// The rule a stored condition expresses, when it is one a [`LinkRule`]
    /// can express exactly.
    fn from_routing(routing: &ConditionalRouting) -> Option<Self> {
        let c = &routing.condition;
        if c.and.is_some() || c.or.is_some() || c.month.is_some() {
            return None;
        }
        // Under Or, any one of several criteria is enough.
        if criteria_count(c) > 1 && c.default_operator == Some(DefaultOperator::Or) {
            return None;
        }
        fn list(c: &Option<StringCondition>) -> Result<Option<Vec<String>>, ()> {
            match c {
                None => Ok(None),
                Some(StringCondition::Eq(v)) => Ok(Some(vec![v.clone()])),
                Some(StringCondition::In(v)) => Ok(Some(v.clone())),
                Some(_) => Err(()),
            }
        }
        fn numbers(c: &Option<NumericCondition>) -> Result<Option<Vec<i32>>, ()> {
            match c {
                None => Ok(None),
                Some(NumericCondition::Eq(v)) => Ok(Some(vec![*v])),
                Some(NumericCondition::In(v)) => Ok(Some(v.clone())),
                Some(_) => Err(()),
            }
        }
        // None: not set. Some(None): set, but not expressible, so the rule is not.
        fn all<T>(converted: Option<Option<Vec<T>>>) -> Option<Option<Vec<T>>> {
            match converted {
                None => Some(None),
                Some(None) => None,
                Some(Some(v)) => Some(Some(v)),
            }
        }
        let days_of_week = all(numbers(&c.day_of_week)
            .ok()?
            .map(|days| days.into_iter().map(Weekday::from_number).collect::<Option<Vec<_>>>()))?;
        let days_of_month = all(numbers(&c.day_of_month)
            .ok()?
            .map(|days| days.into_iter().map(|d| u8::try_from(d).ok().filter(|d| (1..=31).contains(d))).collect::<Option<Vec<_>>>()))?;
        let dates = match &c.date {
            None => None,
            Some(DateCondition::Eq(date)) => Some(vec![date.clone()]),
            Some(DateCondition::In(dates)) => Some(dates.clone()),
            Some(_) => return None,
        };
        let dates = all(dates.map(|dates| {
            // The dashboard stores YYYY-MM-DD.
            dates
                .iter()
                .map(|d| {
                    NaiveDate::parse_from_str(d, ROUTER_DATE)
                        .or_else(|_| NaiveDate::parse_from_str(d, "%Y-%m-%d"))
                        .ok()
                        .map(|d| d.format("%Y-%m-%d").to_string())
                })
                .collect::<Option<Vec<_>>>()
        }))?;
        let percent = match &c.rnd {
            None => None,
            Some(NumericCondition::Lt(n)) => Some(u8::try_from(*n).ok().filter(|n| (1..=99).contains(n))?),
            Some(_) => return None,
        };
        let rule = LinkRule {
            destination: routing.dest.clone()?,
            countries: list(&c.country).ok()?,
            languages: list(&c.lang).ok()?,
            operating_systems: list(&c.os).ok()?,
            browsers: list(&c.ua).ok()?,
            devices: list(&c.device).ok()?,
            days_of_week,
            days_of_month,
            dates,
            percent,
        };
        (criteria_count(c) > 0).then_some(rule)
    }
}

fn criteria_count(c: &Condition) -> usize {
    [
        c.country.is_some(),
        c.lang.is_some(),
        c.os.is_some(),
        c.ua.is_some(),
        c.device.is_some(),
        c.day_of_week.is_some(),
        c.day_of_month.is_some(),
        c.date.is_some(),
        c.rnd.is_some(),
        c.month.is_some(),
    ]
    .iter()
    .filter(|set| **set)
    .count()
}

/// The routing policy for `rules`: no rules is a plain link.
pub fn policy_for(rules: &[LinkRule], check_destination: impl Fn(&str) -> Result<String, ApiError>) -> Result<RoutingPolicy, ApiError> {
    if rules.len() > MAX_RULES {
        return Err(ApiError::validation(format!("At most {MAX_RULES} rules per link ({} given)", rules.len())));
    }
    if rules.is_empty() {
        return Ok(RoutingPolicy::Basic);
    }
    let conditions = rules
        .iter()
        .enumerate()
        .map(|(i, rule)| rule.to_routing(i, &check_destination))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(RoutingPolicy::Conditional { conditions })
}

/// Whether tools may replace this link's rules. Other kinds of routing
/// (challenge, file, mirroring) are set up outside the tools and kept.
pub fn rules_editable(policy: &RoutingPolicy) -> bool {
    matches!(policy, RoutingPolicy::Basic | RoutingPolicy::Conditional { .. })
}

/// A link's rules, if its routing is nothing but rules a [`LinkRule`] can
/// express. `None` for any other routing.
pub fn link_rules(policy: &RoutingPolicy) -> Option<Vec<LinkRule>> {
    match policy {
        RoutingPolicy::Basic => Some(Vec::new()),
        RoutingPolicy::Conditional { conditions } => conditions.iter().map(LinkRule::from_routing).collect(),
        _ => None,
    }
}

/// A link's rules as tools show them. A rule set up in the dashboard that a
/// [`LinkRule`] cannot express is shown as it is stored, with a note.
pub fn rule_views(policy: &RoutingPolicy) -> Vec<Value> {
    let RoutingPolicy::Conditional { conditions } = policy else { return Vec::new() };
    conditions
        .iter()
        .map(|routing| match LinkRule::from_routing(routing) {
            Some(rule) => serde_json::to_value(rule).unwrap_or(Value::Null),
            None => json!({
                "destination": routing.dest,
                "condition": routing.condition,
                "note": "Set up in the Shortas dashboard in a form these tools cannot show as criteria. \
                         update_link with rules replaces it.",
            }),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(d: &str) -> Result<String, ApiError> {
        if d.starts_with("https://") { Ok(d.to_string()) } else { Err(ApiError::validation("bad url")) }
    }

    fn rule() -> LinkRule {
        LinkRule { destination: "https://m.example.com".into(), ..Default::default() }
    }

    #[test]
    fn every_criterion_becomes_what_the_router_evaluates_with_and() {
        let r = LinkRule {
            countries: Some(vec!["us".into(), " gb ".into()]),
            languages: Some(vec!["DE".into()]),
            operating_systems: Some(vec!["iOS".into()]),
            browsers: Some(vec!["Mobile Safari".into()]),
            devices: Some(vec!["iPhone".into()]),
            days_of_week: Some(vec![Weekday::Sunday, Weekday::Saturday]),
            days_of_month: Some(vec![1, 31]),
            dates: Some(vec!["2026-12-24".into()]),
            percent: Some(30),
            ..rule()
        };
        let routing = r.to_routing(2, url).unwrap();
        assert_eq!(routing.key, "cond-2");
        assert_eq!(routing.dest.as_deref(), Some("https://m.example.com"));
        assert_eq!(
            serde_json::to_value(&routing.condition).unwrap(),
            json!({
                "default_operator": "And",
                "country": { "in": ["US", "GB"] },
                "lang": { "in": ["de"] },
                "os": { "in": ["iOS"] },
                "ua": { "in": ["Mobile Safari"] },
                "device": { "in": ["iPhone"] },
                "day_of_week": { "in": [0, 6] },
                "day_of_month": { "in": [1, 31] },
                "date": { "in": ["20261224"] },
                "rnd": { "lt": 30 },
            })
        );
        assert_eq!(LinkRule::from_routing(&routing), Some(LinkRule {
            countries: Some(vec!["US".into(), "GB".into()]),
            languages: Some(vec!["de".into()]),
            ..r
        }));
    }

    #[test]
    fn bad_rules_are_named_by_position() {
        let cases = [
            (rule(), "at least one criterion"),
            (LinkRule { destination: "ftp://x".into(), percent: Some(5), ..rule() }, "bad url"),
            (LinkRule { countries: Some(vec!["USA".into()]), ..rule() }, "'USA' in countries is not a two-letter code"),
            (LinkRule { countries: Some(vec![" ".into()]), ..rule() }, "countries is empty"),
            (LinkRule { days_of_month: Some(vec![0]), ..rule() }, "1 to 31"),
            (LinkRule { dates: Some(vec!["24.12.2026".into()]), ..rule() }, "not a YYYY-MM-DD date"),
            (LinkRule { percent: Some(100), ..rule() }, "1 to 99"),
            (LinkRule { days_of_week: Some(vec![]), ..rule() }, "days_of_week is empty"),
        ];
        for (r, expected) in cases {
            let err = r.to_routing(3, url).unwrap_err();
            assert!(err.message.starts_with("Rule 3: ") && err.message.contains(expected), "{}", err.message);
        }
    }

    #[test]
    fn no_rules_is_a_plain_link_and_too_many_are_refused() {
        assert_eq!(policy_for(&[], url).unwrap(), RoutingPolicy::Basic);
        let many = vec![LinkRule { percent: Some(10), ..rule() }; MAX_RULES + 1];
        assert!(policy_for(&many, url).unwrap_err().message.contains("At most 20 rules"));
        let RoutingPolicy::Conditional { conditions } = policy_for(&many[..2], url).unwrap() else { panic!() };
        assert_eq!(conditions.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["cond-0", "cond-1"]);
    }

    #[test]
    fn dashboard_rules_these_tools_cannot_express_are_shown_as_stored() {
        let stored = |condition: Value| RoutingPolicy::Conditional {
            conditions: vec![ConditionalRouting {
                key: "mobile".into(),
                condition: serde_json::from_value(condition).unwrap(),
                dest: Some("https://m.example.com".into()),
            }],
        };
        // A single criterion needs no operator; eq reads as a one-value list.
        assert_eq!(
            rule_views(&stored(json!({ "os": { "eq": "Android" } }))),
            vec![json!({ "destination": "https://m.example.com", "operating_systems": ["Android"] })]
        );
        // Rules set in the dashboard all have to match, and use its date form.
        assert_eq!(
            rule_views(&stored(json!({ "os": { "eq": "Android" }, "date": { "eq": "2026-12-24" }, "rnd": { "lt": 30 } }))),
            vec![json!({
                "destination": "https://m.example.com",
                "operating_systems": ["Android"],
                "dates": ["2026-12-24"],
                "percent": 30,
            })]
        );
        for condition in [
            json!({ "default_operator": "Or", "os": { "eq": "Android" }, "country": { "eq": "US" } }),
            json!({ "date": { "gt": "2026-12-24" } }),
            json!({ "os": { "starts": "Win" } }),
            json!({ "month": { "eq": 12 } }),
            json!({ "rnd": { "gt": 30 } }),
            json!({ "default_operator": "And", "and": [{ "os": { "eq": "iOS" } }] }),
        ] {
            let views = rule_views(&stored(condition.clone()));
            assert!(views[0]["note"].is_string(), "{condition}");
            assert_eq!(views[0]["destination"], "https://m.example.com");
        }
        assert!(rule_views(&RoutingPolicy::Basic).is_empty());
    }

    #[test]
    fn only_plain_and_conditional_links_take_rules() {
        assert!(rules_editable(&RoutingPolicy::Basic));
        assert!(rules_editable(&RoutingPolicy::Conditional { conditions: vec![] }));
        assert!(!rules_editable(&RoutingPolicy::Mirroring));
    }
}
