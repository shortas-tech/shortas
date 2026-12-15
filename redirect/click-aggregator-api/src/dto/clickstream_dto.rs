use serde::{Deserialize, Serialize};
use salvo::oapi::ToSchema;
use chrono::{DateTime, Utc};
use crate::model::clickstream::ClickStreamItem;

/// Data Transfer Object for ClickStreamItem API responses
#[derive(Clone, Serialize, Deserialize, Debug, ToSchema)]
pub struct ClickStreamItemDto {
    /// Unique identifier for the click stream item
    pub id: String,
    /// Owner of the route
    pub owner_id: String,
    /// Creator of the route
    pub creator_id: String,
    /// Route identifier
    pub route_id: String,
    /// Workspace identifier
    pub workspace_id: String,
    /// Timestamp when the click occurred
    pub created: DateTime<Utc>,
    /// Destination URL
    pub dest: String,
    /// IP address of the clicker
    pub ip: String,
    /// Geographic continent (optional)
    pub continent: Option<String>,
    /// Geographic country (optional)
    pub country: Option<String>,
    /// Geographic location (optional)
    pub location: Option<String>,
    /// Operating system family (optional)
    pub os_family: Option<String>,
    /// Operating system version (optional)
    pub os_version: Option<String>,
    /// User agent family (optional)
    pub user_agent_family: Option<String>,
    /// User agent version (optional)
    pub user_agent_version: Option<String>,
    /// Device brand (optional)
    pub device_brand: Option<String>,
    /// Device family (optional)
    pub device_family: Option<String>,
    /// Device model (optional)
    pub device_model: Option<String>,
    /// First session timestamp (optional)
    pub session_first: Option<DateTime<Utc>>,
    /// Number of clicks in session (optional)
    pub session_clicks: Option<u64>,
    /// Whether this is a unique click
    pub is_unique: bool,
    /// Whether this click is from a bot
    pub is_bot: bool,
}

/// Response wrapper for click stream queries
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ClickStreamResponseDto {
    /// List of click stream items
    pub items: Vec<ClickStreamItemDto>,
    /// Total count of items (for pagination)
    pub total: u64,
    /// Current page offset
    pub offset: u32,
    /// Current page limit
    pub limit: u32,
    /// Whether there are more pages
    pub has_more: bool,
}

impl From<ClickStreamItem> for ClickStreamItemDto {
    fn from(item: ClickStreamItem) -> Self {
        use crate::model::clickstream::{UNKNOWN, epoch_datetime};

        // Convert "_unknown" values to None for API responses
        let to_option = |s: String| {
            if s == UNKNOWN { None } else { Some(s) }
        };

        Self {
            id: item.id,
            owner_id: item.owner_id,
            creator_id: item.creator_id,
            route_id: item.route_id,
            workspace_id: item.workspace_id,
            created: item.created,
            dest: item.dest,
            ip: item.ip,
            continent: to_option(item.continent),
            country: to_option(item.country),
            location: to_option(item.location),
            os_family: to_option(item.os_family),
            os_version: to_option(item.os_version),
            user_agent_family: to_option(item.user_agent_family),
            user_agent_version: to_option(item.user_agent_version),
            device_brand: to_option(item.device_brand),
            device_family: to_option(item.device_family),
            device_model: to_option(item.device_model),
            session_first: if item.session_first == epoch_datetime() { None } else { Some(item.session_first) },
            session_clicks: if item.session_clicks == 0 { None } else { Some(item.session_clicks) },
            is_unique: item.is_unique,
            is_bot: item.is_bot,
        }
    }
}

impl From<&ClickStreamItem> for ClickStreamItemDto {
    fn from(item: &ClickStreamItem) -> Self {
        use crate::model::clickstream::{UNKNOWN, epoch_datetime};

        // Convert "_unknown" values to None for API responses
        let to_option = |s: &String| {
            if s == UNKNOWN { None } else { Some(s.clone()) }
        };

        Self {
            id: item.id.clone(),
            owner_id: item.owner_id.clone(),
            creator_id: item.creator_id.clone(),
            route_id: item.route_id.clone(),
            workspace_id: item.workspace_id.clone(),
            created: item.created,
            dest: item.dest.clone(),
            ip: item.ip.clone(),
            continent: to_option(&item.continent),
            country: to_option(&item.country),
            location: to_option(&item.location),
            os_family: to_option(&item.os_family),
            os_version: to_option(&item.os_version),
            user_agent_family: to_option(&item.user_agent_family),
            user_agent_version: to_option(&item.user_agent_version),
            device_brand: to_option(&item.device_brand),
            device_family: to_option(&item.device_family),
            device_model: to_option(&item.device_model),
            session_first: if item.session_first == epoch_datetime() { None } else { Some(item.session_first) },
            session_clicks: if item.session_clicks == 0 { None } else { Some(item.session_clicks) },
            is_unique: item.is_unique,
            is_bot: item.is_bot,
        }
    }
}


/// Daily click statistics
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct DailyStatsDto {
    pub date: String,
    pub total_clicks: u64,
    pub unique_clicks: u64,
    pub bot_clicks: u64,
    pub human_clicks: u64,
    pub unique_ips: u64,
}

/// Hourly click statistics
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct HourlyStatsDto {
    pub hour: DateTime<Utc>,
    pub total_clicks: u64,
    pub unique_clicks: u64,
    pub bot_clicks: u64,
    pub human_clicks: u64,
    pub unique_ips: u64,
}

/// Geographic statistics
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct GeographicStatsDto {
    pub continent: Option<String>,
    pub country: String,
    pub location: Option<String>,
    pub total_clicks: u64,
    pub unique_clicks: u64,
    pub unique_ips: u64,
}

/// Device statistics
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct DeviceStatsDto {
    pub device_family: String,
    pub os_family: String,
    pub total_clicks: u64,
    pub unique_clicks: u64,
}

/// Browser statistics
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct BrowserStatsDto {
    pub user_agent_family: String,
    pub user_agent_version: Option<String>,
    pub total_clicks: u64,
    pub unique_clicks: u64,
}

/// Route performance statistics
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RoutePerformanceDto {
    pub route_id: String,
    pub total_clicks: u64,
    pub unique_visitors: u64,
    pub bot_clicks: u64,
    pub human_clicks: u64,
    pub countries_reached: u64,
    pub device_types: u64,
}

/// Top destination statistics
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TopDestinationDto {
    pub dest: String,
    pub total_clicks: u64,
    pub unique_visitors: u64,
}

/// Traffic type (bot vs human) statistics
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TrafficTypeStatsDto {
    pub is_bot: bool,
    pub total_clicks: u64,
    pub unique_ips: u64,
}

/// Totals of a whole period
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct SummaryStatsDto {
    pub total_clicks: u64,
    /// First clicks of a visitor on a route within 30 minutes
    pub unique_clicks: u64,
    pub bot_clicks: u64,
    pub human_clicks: u64,
    /// Distinct IPs, each counted once across the whole period (approximate)
    pub visitors: u64,
}

/// Clicks in one hour of one weekday, in the requested time zone
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ActivityCellDto {
    /// 1 = Monday ... 7 = Sunday
    pub weekday: u8,
    /// 0 ... 23
    pub hour: u8,
    pub total_clicks: u64,
    pub unique_clicks: u64,
}

/// Clicks from one traffic source
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct SourceStatsDto {
    /// `app:<slug>` for an in-app browser, `_direct`, or a referrer host
    pub source: String,
    pub total_clicks: u64,
    pub unique_clicks: u64,
    pub unique_ips: u64,
}

/// The largest traffic sources of a period
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct SourcesStatsDto {
    /// Largest first, at most `limit`
    pub sources: Vec<SourceStatsDto>,
    /// Clicks with a recorded source, in all sources, listed or not
    pub recorded_clicks: u64,
    /// Clicks made before sources were recorded
    pub not_recorded: u64,
    /// First day any source was recorded
    pub recorded_since: Option<String>,
}

/// Clicks served by one variant of a conditional route
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct VariantStatsDto {
    /// Key of the rule that matched, or `_default`
    pub variant: String,
    pub total_clicks: u64,
    pub unique_clicks: u64,
    pub unique_ips: u64,
}

/// Clicks per variant of a period
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct VariantsStatsDto {
    /// Largest first
    pub variants: Vec<VariantStatsDto>,
    /// Clicks made while the route had no conditional routing
    pub no_variant: u64,
    /// Clicks made before variants were recorded
    pub not_recorded: u64,
    /// First day any variant was recorded
    pub recorded_since: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::clickstream::epoch_datetime;

    #[test]
    fn test_unknown_fields_become_none() {
        let item = ClickStreamItem::default();
        let dto: ClickStreamItemDto = item.into();
        assert_eq!(dto.continent, None);
        assert_eq!(dto.country, None);
        assert_eq!(dto.os_family, None);
        assert_eq!(dto.device_family, None);
        assert_eq!(dto.session_first, None);
        assert_eq!(dto.session_clicks, None);
    }

    #[test]
    fn test_known_fields_are_preserved() {
        let mut item = ClickStreamItem::default();
        item.country = "US".to_string();
        item.device_family = "iPhone".to_string();
        item.session_clicks = 3;
        item.session_first = chrono::Utc::now();

        let dto: ClickStreamItemDto = item.clone().into();
        assert_eq!(dto.country, Some("US".to_string()));
        assert_eq!(dto.device_family, Some("iPhone".to_string()));
        assert_eq!(dto.session_clicks, Some(3));
        assert!(dto.session_first.is_some());
    }

    #[test]
    fn test_from_owned_and_from_ref_agree() {
        let mut item = ClickStreamItem::default();
        item.country = "FR".to_string();
        item.session_clicks = 5;

        let from_ref: ClickStreamItemDto = (&item).into();
        let from_owned: ClickStreamItemDto = item.into();

        assert_eq!(from_ref.country, from_owned.country);
        assert_eq!(from_ref.session_clicks, from_owned.session_clicks);
        assert_eq!(from_ref.id, from_owned.id);
    }

    #[test]
    fn test_epoch_session_first_maps_to_none_but_nonepoch_maps_to_some() {
        let mut item = ClickStreamItem::default();
        item.session_first = epoch_datetime();
        let dto: ClickStreamItemDto = (&item).into();
        assert_eq!(dto.session_first, None);

        item.session_first = epoch_datetime() + chrono::Duration::seconds(1);
        let dto: ClickStreamItemDto = (&item).into();
        assert!(dto.session_first.is_some());
    }
}
