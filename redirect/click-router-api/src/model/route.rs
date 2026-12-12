use serde::{Deserialize, Serialize};
use serde_json::Value;
use salvo::oapi::ToSchema;

use super::condition::Condition;

#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub enum RoutingTerminal {
    #[default]
    External,
    Internal,
    Middleware,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub enum DestinationFormat {
    #[default]
    Http,
    Native,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub struct FileRouting {
    pub content_type: String,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ConditionalRouting {
    pub key: String,
    pub condition: Condition,
    /// Destination URL for this condition branch
    pub dest: Option<String>,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub struct ChallengeRouting {
    pub key: String,
    pub source: String,
    pub challenge_type: String,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum RoutingPolicy {
    #[default]
    Basic,
    Conditional(Vec<ConditionalRouting>),
    Challenge(ChallengeRouting),
    File(FileRouting),
    Mirroring,
    Unknown,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub struct RouteProperties {
    pub route_id: Option<String>,
    pub domain_id: Option<String>,
    pub owner_id: Option<String>,
    pub creator_id: Option<String>,
    pub workspace_id: Option<String>,
    pub scripts: Option<Vec<String>>,
    pub tags: Option<Vec<String>>,
    pub custom: Option<Value>,
    pub native: Option<Value>,
    pub bundling: Option<Value>,
    #[serde(default)]
    pub opengraph: bool,
    #[serde(default)]
    pub allow_debug: bool,
    #[serde(default)]
    pub conversion_opt_out: bool,
    #[serde(default)]
    pub track_conversions: bool,
    /// Link preview title
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub og_title: Option<String>,
    /// Link preview description
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub og_description: Option<String>,
    /// Link preview image URL (https)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub og_image_url: Option<String>,
}

impl Default for RouteProperties {
    fn default() -> Self {
        Self {
            route_id: Default::default(),
            domain_id: Default::default(),
            owner_id: Default::default(),
            creator_id: Default::default(),
            workspace_id: Default::default(),
            scripts: Default::default(),
            tags: Default::default(),
            custom: Default::default(),
            native: Default::default(),
            bundling: Default::default(),
            opengraph: false,
            allow_debug: false,
            conversion_opt_out: false,
            track_conversions: false,
            og_title: None,
            og_description: None,
            og_image_url: None,
        }
    }
}

#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub enum BlockedReason {
    Resoned(String),
    #[default]
    Unknown,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub enum RouteStatus {
    #[default]
    Active,
    Blocked(BlockedReason),
}

#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Route {
    pub switch: String,
    pub link: String,
    pub dest: Option<String>,
    #[serde(default)]
    pub dest_format: DestinationFormat,
    pub code: Option<u16>,
    pub ttl: Option<u64>,
    #[serde(default)]
    pub status: RouteStatus,
    #[serde(default)]
    pub terminal: RoutingTerminal,
    #[serde(default)]
    pub policy: RoutingPolicy,
    #[serde(default)]
    pub properties: RouteProperties,
}

impl Route {
    pub fn new(
        switch: String,
        link: String,
        dest: Option<String>,
        properties: RouteProperties,
    ) -> Self {
        Route {
            switch,
            link,
            dest,
            properties,
            ..Default::default()
        }
    }

    /// Build a route family from a conditional route.
    /// Returns the master route plus child routes for each condition branch.
    /// The master route's conditional policy will have dest stripped (destinations only live in child routes).
    /// If the route is not conditional, returns just the route itself.
    pub fn build_family(self) -> Vec<Route> {
        match &self.policy {
            RoutingPolicy::Conditional(conditions) => {
                let mut family = Vec::with_capacity(conditions.len() + 1);

                // Create child routes for each condition (with their destinations)
                // Child routes do NOT get route_id - only master has it for lookup
                for cond in conditions {
                    let mut child_properties = self.properties.clone();
                    child_properties.route_id = None; // Clear route_id for child routes

                    let child = Route {
                        switch: cond.key.clone(),
                        link: self.link.clone(),
                        dest: cond.dest.clone(),
                        dest_format: self.dest_format.clone(),
                        code: self.code,
                        ttl: self.ttl,
                        status: self.status.clone(),
                        terminal: self.terminal.clone(),
                        policy: RoutingPolicy::Basic,
                        properties: child_properties,
                    };
                    family.push(child);
                }

                // Build master route with dest stripped from conditions
                // (destinations are derived from child routes by key)
                let stripped_conditions: Vec<ConditionalRouting> = conditions
                    .iter()
                    .map(|c| ConditionalRouting {
                        key: c.key.clone(),
                        condition: c.condition.clone(),
                        dest: None,
                    })
                    .collect();

                let master = Route {
                    policy: RoutingPolicy::Conditional(stripped_conditions),
                    ..self
                };
                family.push(master);

                family
            }
            _ => vec![self],
        }
    }

    /// Check if this route has a conditional policy
    pub fn is_conditional(&self) -> bool {
        matches!(self.policy, RoutingPolicy::Conditional(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basic_route() -> Route {
        Route::new(
            "abc123".to_string(),
            "abc123".to_string(),
            Some("https://example.com".to_string()),
            RouteProperties::default(),
        )
    }

    #[test]
    fn test_is_conditional() {
        let mut route = basic_route();
        assert!(!route.is_conditional());

        route.policy = RoutingPolicy::Conditional(vec![]);
        assert!(route.is_conditional());
    }

    #[test]
    fn test_build_family_non_conditional_returns_self() {
        let route = basic_route();
        let family = route.clone().build_family();
        assert_eq!(family.len(), 1);
        assert_eq!(family[0], route);
    }

    #[test]
    fn test_build_family_conditional_splits_into_children_and_master() {
        let mut route = basic_route();
        route.properties.route_id = Some("route-1".to_string());
        route.policy = RoutingPolicy::Conditional(vec![
            ConditionalRouting {
                key: "mobile".to_string(),
                condition: Condition::default(),
                dest: Some("https://m.example.com".to_string()),
            },
            ConditionalRouting {
                key: "desktop".to_string(),
                condition: Condition::default(),
                dest: Some("https://example.com".to_string()),
            },
        ]);

        let family = route.build_family();
        assert_eq!(family.len(), 3);

        let (children, masters): (Vec<_>, Vec<_>) = family
            .into_iter()
            .partition(|r| matches!(r.policy, RoutingPolicy::Basic));
        assert_eq!(children.len(), 2);
        assert_eq!(masters.len(), 1);

        for child in &children {
            assert!(child.properties.route_id.is_none());
        }
        assert_eq!(
            children.iter().find(|c| c.switch == "mobile").unwrap().dest,
            Some("https://m.example.com".to_string())
        );

        let master = &masters[0];
        assert_eq!(master.properties.route_id, Some("route-1".to_string()));
        match &master.policy {
            RoutingPolicy::Conditional(conditions) => {
                assert_eq!(conditions.len(), 2);
                assert!(conditions.iter().all(|c| c.dest.is_none()));
            }
            other => panic!("expected conditional policy on master, got {other:?}"),
        }
    }

    /// The management API's conditional policy: every criterion it can send
    /// survives, and each rule's destination ends up on its child route.
    #[test]
    fn a_management_api_policy_keeps_every_criterion_and_destination() {
        let policy: RoutingPolicy = serde_json::from_value(serde_json::json!({ "Conditional": [{
            "key": "cond-0",
            "dest": "https://play.example.com",
            "condition": {
                "default_operator": "And",
                "country": { "in": ["US"] }, "lang": { "in": ["en"] }, "device": { "in": ["Pixel 8"] },
                "os": { "in": ["Android"] }, "ua": { "in": ["Chrome Mobile"] },
                "day_of_week": { "in": [1, 2] }, "day_of_month": { "in": [5] },
                "date": { "in": ["20261224"] }, "rnd": { "gt": 30 }
            }
        }]}))
        .unwrap();
        let mut route = basic_route();
        route.policy = policy;
        let family = route.build_family();

        assert_eq!(family[0].switch, "cond-0");
        assert_eq!(family[0].dest.as_deref(), Some("https://play.example.com"));
        let RoutingPolicy::Conditional(conditions) = &family[1].policy else { panic!() };
        let stored = serde_json::to_value(&conditions[0].condition).unwrap();
        for field in ["default_operator", "country", "lang", "device", "os", "ua", "day_of_week", "day_of_month", "date", "rnd"] {
            assert!(stored.get(field).is_some(), "{field} lost: {stored}");
        }
    }
}
