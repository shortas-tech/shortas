//! Route types for URL shortening and conditional routing.

use std::collections::BTreeSet;

use salvo::oapi::ToSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;
use uuid::Uuid;

use super::condition::Condition;

/// Terminal type indicating where the route ends.
#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub enum RoutingTerminal {
    #[default]
    External,
    Internal,
    Middleware,
}

/// Destination format for the route.
#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub enum DestinationFormat {
    #[default]
    Http,
    Native,
}

/// File routing configuration for serving static files.
#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub struct FileRouting {
    pub content_type: String,
}

/// Conditional routing with key, condition expression, and destination.
#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ConditionalRouting {
    pub key: String,
    pub condition: Condition,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<String>,
}

/// Challenge routing for captcha or other verification.
#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub struct ChallengeRouting {
    pub key: String,
    pub source: String,
    pub challenge_type: String,
}

/// Routing policy determining how a route behaves.
#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type")]
pub enum RoutingPolicy {
    #[default]
    Basic,
    Conditional {
        conditions: Vec<ConditionalRouting>,
    },
    Challenge {
        challenge: Option<ChallengeRouting>,
    },
    File {
        file: Option<FileRouting>,
    },
    Mirroring,
    Unknown,
}

impl RoutingPolicy {
    /// Get the policy type as a string.
    pub fn policy_type(&self) -> &'static str {
        match self {
            RoutingPolicy::Basic => "Basic",
            RoutingPolicy::Conditional { .. } => "Conditional",
            RoutingPolicy::Challenge { .. } => "Challenge",
            RoutingPolicy::File { .. } => "File",
            RoutingPolicy::Mirroring => "Mirroring",
            RoutingPolicy::Unknown => "Unknown",
        }
    }
}

/// Reason why a route is blocked.
#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub enum BlockedReason {
    Reasoned(String),
    #[default]
    Unknown,
}

/// Route status indicating if it's active or blocked.
#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub enum RouteStatus {
    #[default]
    Active,
    Blocked(BlockedReason),
}

impl RouteStatus {
    /// Check if the route is active.
    pub fn is_active(&self) -> bool {
        matches!(self, RouteStatus::Active)
    }

    /// Get the status as a string for database storage.
    pub fn as_str(&self) -> &'static str {
        match self {
            RouteStatus::Active => "Active",
            RouteStatus::Blocked(_) => "Blocked",
        }
    }

    /// Why the route is blocked, as stored next to the status.
    pub fn reason(&self) -> Option<&str> {
        match self {
            RouteStatus::Blocked(BlockedReason::Reasoned(reason)) => Some(reason),
            _ => None,
        }
    }

    /// The status as stored: `Blocked` with its reason, if it has one.
    pub fn from_stored(status: &str, reason: Option<String>) -> Self {
        match status {
            "Blocked" => RouteStatus::Blocked(reason.map(BlockedReason::Reasoned).unwrap_or_default()),
            _ => RouteStatus::Active,
        }
    }
}

/// QR code settings for a route.
#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub struct QrSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dot_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fg_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center_image_url: Option<String>,
}

/// Route properties containing metadata and configuration.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, ToSchema)]
pub struct RouteProperties {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator_id: Option<String>,
    /// The workspace it belongs to. Its Owner is the route's Owner.
    pub workspace_id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scripts: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundling: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qr_settings: Option<QrSettings>,
    #[serde(default)]
    pub opengraph: bool,
    #[serde(default)]
    pub allow_debug: bool,
    /// Set by users to keep click IDs off this route's destination.
    #[serde(default)]
    pub conversion_opt_out: bool,
    /// Computed when the route is saved; see `route_coverage`.
    #[serde(default)]
    pub track_conversions: bool,
    /// What link-preview crawlers are shown while `opengraph` is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub og_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub og_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub og_image_url: Option<String>,
}

impl Default for RouteProperties {
    fn default() -> Self {
        Self {
            route_id: None,
            domain_id: None,
            owner_id: None,
            creator_id: None,
            workspace_id: Uuid::nil(),
            scripts: None,
            tags: None,
            custom: None,
            native: None,
            bundling: None,
            qr_settings: None,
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

/// Core route entity.
#[derive(Default, Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Route {
    pub id: Uuid,
    pub switch: String,
    pub link: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dest: Option<String>,
    #[serde(default)]
    pub dest_format: DestinationFormat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttl: Option<u64>,
    #[serde(default)]
    pub status: RouteStatus,
    #[serde(default)]
    pub terminal: RoutingTerminal,
    #[serde(default)]
    pub policy: RoutingPolicy,
    #[serde(default)]
    pub properties: RouteProperties,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_id: Option<Uuid>,
    /// Set only by plan reconcile; never sent to the router, which gets the
    /// route as blocked instead (see `RouteService`'s `served`).
    #[serde(default, skip_serializing)]
    pub suspended_by_plan: bool,
    /// Blocked by a system administrator. Read only: set and cleared through
    /// the admin API, never sent to the router (see `served`).
    #[serde(default, skip_serializing)]
    pub admin_blocked: bool,
    /// The Owner of the route's workspace is blocked. Read only, computed
    /// when the route is loaded; never sent to the router.
    #[serde(default, skip_serializing)]
    pub owner_blocked: bool,
}

impl Route {
    /// Create a new route with the given parameters.
    pub fn new(switch: String, link: String, dest: Option<String>, properties: RouteProperties) -> Self {
        Route {
            id: Uuid::new_v4(),
            switch,
            link,
            dest,
            properties,
            ..Default::default()
        }
    }

    /// The router lowercases requested paths, so links are stored that way.
    pub fn normalize_link(&mut self) {
        self.link.make_ascii_lowercase();
    }

    /// Whether the link is under the path of the conversion endpoints.
    pub fn link_is_reserved(&self) -> bool {
        let link = self.link.trim_start_matches('/').to_ascii_lowercase();
        link.strip_prefix(".well-known/shortas")
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    /// Build a route family from a conditional route.
    ///
    /// Returns the master route plus child routes for each condition branch.
    /// The master route's conditional policy will have dest stripped (destinations only live in child routes).
    /// If the route is not conditional, returns just the route itself.
    pub fn build_family(self) -> Vec<Route> {
        match &self.policy {
            RoutingPolicy::Conditional { conditions } => {
                let mut family = Vec::with_capacity(conditions.len() + 1);

                // Create child routes for each condition (with their destinations)
                // Child routes do NOT get route_id - only master has it for lookup
                for cond in conditions {
                    let mut child_properties = self.properties.clone();
                    child_properties.route_id = None; // Clear route_id for child routes

                    let child = Route {
                        id: Uuid::new_v4(),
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
                        domain_id: self.domain_id,
                        suspended_by_plan: self.suspended_by_plan,
                        admin_blocked: self.admin_blocked,
                        owner_blocked: self.owner_blocked,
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
                    policy: RoutingPolicy::Conditional {
                        conditions: stripped_conditions,
                    },
                    ..self
                };
                family.push(master);

                family
            }
            _ => vec![self],
        }
    }

    /// All destinations, from the route itself and from its conditions.
    pub fn destinations(&self) -> impl Iterator<Item = &str> {
        let conditions: &[ConditionalRouting] = match &self.policy {
            RoutingPolicy::Conditional { conditions } => conditions,
            _ => &[],
        };
        self.dest
            .iter()
            .chain(conditions.iter().filter_map(|c| c.dest.as_ref()))
            .map(String::as_str)
    }

    /// The distinct web addresses this route can lead to. App links such as
    /// `myapp://` are left out: there is no threat list to check them against.
    pub fn web_destinations(&self) -> BTreeSet<&str> {
        self.destinations()
            .filter(|dest| Url::parse(dest).is_ok_and(|u| matches!(u.scheme(), "http" | "https")))
            .collect()
    }

    /// Check if this route has a conditional policy.
    pub fn is_conditional(&self) -> bool {
        matches!(self.policy, RoutingPolicy::Conditional { .. })
    }

    /// Get the route's full URL path (domain + link).
    pub fn full_path(&self, domain_name: &str) -> String {
        format!("{}/{}", domain_name, self.link)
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
    fn test_route_new_sets_random_id_and_defaults() {
        let route = basic_route();
        assert_eq!(route.switch, "abc123");
        assert_eq!(route.dest, Some("https://example.com".to_string()));
        assert_eq!(route.policy, RoutingPolicy::Basic);
        assert_eq!(route.status, RouteStatus::Active);
        assert!(!route.id.is_nil());

        let other = basic_route();
        assert_ne!(route.id, other.id, "each new route should get a fresh id");
    }

    #[test]
    fn test_is_conditional() {
        let mut route = basic_route();
        assert!(!route.is_conditional());

        route.policy = RoutingPolicy::Conditional { conditions: vec![] };
        assert!(route.is_conditional());
    }

    #[test]
    fn test_full_path() {
        let route = basic_route();
        assert_eq!(route.full_path("example.com"), "example.com/abc123");
    }

    #[test]
    fn test_route_status_is_active_and_as_str() {
        assert!(RouteStatus::Active.is_active());
        assert_eq!(RouteStatus::Active.as_str(), "Active");

        let blocked = RouteStatus::Blocked(BlockedReason::Reasoned("spam".to_string()));
        assert!(!blocked.is_active());
        assert_eq!(blocked.as_str(), "Blocked");
    }

    #[test]
    fn test_routing_policy_type() {
        assert_eq!(RoutingPolicy::Basic.policy_type(), "Basic");
        assert_eq!(
            RoutingPolicy::Conditional { conditions: vec![] }.policy_type(),
            "Conditional"
        );
        assert_eq!(
            RoutingPolicy::Challenge { challenge: None }.policy_type(),
            "Challenge"
        );
        assert_eq!(RoutingPolicy::File { file: None }.policy_type(), "File");
        assert_eq!(RoutingPolicy::Mirroring.policy_type(), "Mirroring");
        assert_eq!(RoutingPolicy::Unknown.policy_type(), "Unknown");
    }

    #[test]
    fn test_build_family_non_conditional_returns_self() {
        let route = basic_route();
        let route_id = route.id;
        let family = route.build_family();
        assert_eq!(family.len(), 1);
        assert_eq!(family[0].id, route_id);
    }

    fn conditional_route(dest: Option<&str>, condition_dests: &[Option<&str>]) -> Route {
        Route {
            dest: dest.map(str::to_string),
            policy: RoutingPolicy::Conditional {
                conditions: condition_dests
                    .iter()
                    .map(|dest| ConditionalRouting { dest: dest.map(str::to_string), ..Default::default() })
                    .collect(),
            },
            ..basic_route()
        }
    }

    #[test]
    fn web_destinations_cover_main_and_conditions() {
        let found = |route: &Route| route.web_destinations().into_iter().map(str::to_string).collect::<Vec<_>>();

        assert_eq!(found(&basic_route()), ["https://example.com"]);
        assert_eq!(
            found(&conditional_route(Some("https://b.com"), &[Some("http://a.com"), None, Some("https://b.com")])),
            ["http://a.com", "https://b.com"],
            "duplicates are listed once"
        );
        assert_eq!(found(&conditional_route(None, &[Some("https://a.com")])), ["https://a.com"]);
        assert_eq!(found(&conditional_route(Some("myapp://open"), &[Some("https://a.com")])), ["https://a.com"]);
        assert!(found(&conditional_route(Some("myapp://open"), &[None])).is_empty());
    }

    #[test]
    fn test_build_family_conditional_splits_into_children_and_master() {
        let mut route = basic_route();
        route.properties.route_id = Some("route-1".to_string());
        route.policy = RoutingPolicy::Conditional {
            conditions: vec![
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
            ],
        };

        let family = route.build_family();
        // 2 children + 1 master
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
        assert_eq!(
            children.iter().find(|c| c.switch == "desktop").unwrap().dest,
            Some("https://example.com".to_string())
        );

        let master = &masters[0];
        assert_eq!(master.properties.route_id, Some("route-1".to_string()));
        match &master.policy {
            RoutingPolicy::Conditional { conditions } => {
                assert_eq!(conditions.len(), 2);
                assert!(conditions.iter().all(|c| c.dest.is_none()));
            }
            other => panic!("expected conditional policy on master, got {other:?}"),
        }
    }

    #[test]
    fn conversion_path_is_reserved() {
        let reserved = |link: &str| Route { link: link.into(), ..Default::default() }.link_is_reserved();
        for link in [".well-known/shortas", "/.well-known/shortas/x", ".Well-Known/Shortas/c/a.js"] {
            assert!(reserved(link), "{link}");
        }
        for link in ["conversions/track", ".well-known/shortasx", ".well-known/other", "x/.well-known/shortas/"] {
            assert!(!reserved(link), "{link}");
        }
    }
}
