use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ChangeAction {
    Created,
    Updated,
    Deleted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteChangedMessage {
    pub route_id: String,
    pub action: ChangeAction,
    pub public: RouteDto,
    #[serde(default)]
    pub private: RouteChangedPrivate,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteChangedPrivate {
    pub previous_dest: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RouteDto {
    pub switch: String,
    pub link: String,
    pub dest: Option<String>,
    pub dest_format: String,
    pub code: Option<u16>,
    pub ttl: Option<u64>,
    pub status: String,
    pub terminal: String,
    #[serde(default)]
    pub policy: Value,
    pub properties: RoutePropertiesDto,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct RoutePropertiesDto {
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub og_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub og_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub og_image_url: Option<String>,
}

impl RouteChangedMessage {
    pub fn owner_id(&self) -> Option<&str> {
        self.public.properties.owner_id.as_deref()
    }

    pub fn dest(&self) -> Option<&str> {
        self.public.dest.as_deref()
    }

    pub fn previous_dest(&self) -> Option<&str> {
        self.private.previous_dest.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(properties: serde_json::Value) -> RouteChangedMessage {
        serde_json::from_value(serde_json::json!({
            "routeId": "r1", "action": "Updated",
            "public": {
                "switch": "main", "link": "e.com%2Fsale", "dest": "https://e.com", "destFormat": "Http",
                "code": null, "ttl": null, "status": "Active", "terminal": "External",
                "properties": properties
            }
        }))
        .unwrap()
    }

    #[test]
    fn route_changed_message_carries_link_preview_fields() {
        let msg = message(serde_json::json!({
            "opengraph": true, "ogTitle": "Spring sale", "ogDescription": "Everything 20% off",
            "ogImageUrl": "https://cdn.example.com/card.png"
        }));
        let props = &msg.public.properties;
        assert_eq!(props.og_title.as_deref(), Some("Spring sale"));
        assert_eq!(props.og_description.as_deref(), Some("Everything 20% off"));
        assert_eq!(props.og_image_url.as_deref(), Some("https://cdn.example.com/card.png"));
    }

    #[test]
    fn route_changed_message_without_link_preview_fields_is_read() {
        let msg = message(serde_json::json!({ "opengraph": false }));
        assert_eq!(msg.public.properties.og_title, None);
        assert_eq!(msg.dest(), Some("https://e.com"));
    }
}
