//! Click Aggregator API client for analytics data.

use chrono::{DateTime, NaiveDate, Utc};
use reqwest::Client;
use salvo::oapi::ToSchema;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use uuid::Uuid;

use crate::settings::ClickAggregatorSettings;

/// Click Aggregator API client.
pub struct ClickAggregatorClient {
    client: Client,
    base_url: String,
}

// ============================================================================
// Response DTOs matching click-aggregator-api
// ============================================================================

/// A conversion event, refund or rejected event.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct ConversionLogItem {
    pub id: String,
    /// `event` or `refund`.
    pub kind: String,
    /// `pending`, `attributed`, `unattributed` or `rejected`; for refunds
    /// `refunded`, `invalid` or `rejected`.
    pub status: String,
    /// Why an event is unattributed or rejected, or a refund invalid.
    pub reason: String,
    /// The field that made an event invalid.
    pub field: String,
    /// `browser` or `server`.
    pub source: String,
    pub test: bool,
    pub step: String,
    pub event_id: String,
    pub external_id: String,
    pub refund_id: String,
    pub click_id: String,
    pub route_id: String,
    /// Decimal string.
    pub value: Option<String>,
    /// The part of a refund that reduces revenue.
    pub applied: Option<String>,
    pub currency: String,
    pub occurred_at: String,
    pub received_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct ConversionLog {
    pub items: Vec<ConversionLogItem>,
    pub has_more: bool,
}

/// Daily statistics from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DailyStats {
    pub date: String,
    pub total_clicks: i64,
    pub unique_clicks: i64,
    pub bot_clicks: i64,
    pub human_clicks: i64,
    pub unique_ips: i64,
}

#[async_trait::async_trait]
impl crate::domain::traits::ClickCounter for ClickAggregatorClient {
    async fn clicks_between(
        &self,
        owner_id: &str,
        from: NaiveDate,
        to: NaiveDate,
    ) -> crate::domain::entities::Result<u64> {
        let days = self
            .get_daily_stats(Some(owner_id), None, None, Some(from), Some(to))
            .await
            .map_err(|e| crate::domain::entities::ApiError::external_service(e.to_string()))?;
        Ok(days.iter().map(|d| d.total_clicks.max(0) as u64).sum())
    }
}

/// Hourly statistics from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HourlyStats {
    pub hour: String,
    pub total_clicks: i64,
    pub unique_clicks: i64,
    pub bot_clicks: i64,
    pub human_clicks: i64,
    pub unique_ips: i64,
}

/// Geographic statistics from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GeographicStats {
    pub continent: Option<String>,
    pub country: Option<String>,
    pub location: Option<String>,
    pub total_clicks: i64,
    pub unique_clicks: i64,
    pub unique_ips: i64,
}

/// Device statistics from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeviceStats {
    pub device_family: Option<String>,
    pub os_family: Option<String>,
    pub total_clicks: i64,
    pub unique_clicks: i64,
}

/// Browser statistics from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BrowserStats {
    pub user_agent_family: Option<String>,
    pub user_agent_version: Option<String>,
    pub total_clicks: i64,
    pub unique_clicks: i64,
}

/// Route performance statistics from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RoutePerformance {
    pub route_id: String,
    pub route_name: Option<String>,
    pub route_domain_name: Option<String>,
    pub total_clicks: i64,
    pub unique_visitors: i64,
    pub bot_clicks: i64,
    pub human_clicks: i64,
    pub countries_reached: i64,
    pub device_types: i64,
}

/// Top destination statistics from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TopDestination {
    pub dest: String,
    pub total_clicks: i64,
    pub unique_visitors: i64,
}

/// Traffic type statistics from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TrafficTypeStats {
    pub is_bot: bool,
    pub total_clicks: i64,
    pub unique_ips: i64,
}

/// Totals of a whole period from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SummaryStats {
    pub total_clicks: i64,
    /// Sessions: first clicks of a visitor on a route within 30 minutes
    pub unique_clicks: i64,
    pub bot_clicks: i64,
    pub human_clicks: i64,
    /// Distinct IPs, counted once across the whole period
    pub visitors: i64,
}

/// Clicks in one hour of one weekday (1 = Monday), in the asked time zone.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ActivityCell {
    pub weekday: u8,
    pub hour: u8,
    pub total_clicks: i64,
    pub unique_clicks: i64,
}

/// Clicks from one traffic source: `app:<slug>`, `_direct` or a referrer host.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SourceStats {
    pub source: String,
    pub total_clicks: i64,
    pub unique_clicks: i64,
    pub unique_ips: i64,
}

/// The largest traffic sources of a period.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SourcesStats {
    pub sources: Vec<SourceStats>,
    /// Clicks with a recorded source, listed or not
    pub recorded_clicks: i64,
    /// Clicks made before sources were recorded
    pub not_recorded: i64,
    /// First day any source was recorded (YYYY-MM-DD)
    pub recorded_since: Option<String>,
}

/// Clicks served by one variant (rule key, or `_default`) of a route.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct VariantStats {
    pub variant: String,
    pub total_clicks: i64,
    pub unique_clicks: i64,
    pub unique_ips: i64,
}

/// Clicks per variant of a period.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct VariantsStats {
    pub variants: Vec<VariantStats>,
    /// Clicks made while the route had no conditional routing
    pub no_variant: i64,
    /// Clicks made before variants were recorded
    pub not_recorded: i64,
    /// First day any variant was recorded (YYYY-MM-DD)
    pub recorded_since: Option<String>,
}

/// Owner, workspace, route and period filters of a statistics request.
#[derive(Debug, Clone, Copy, Default)]
pub struct StatsScope<'a> {
    pub owner_id: Option<&'a str>,
    pub workspace_id: Option<&'a str>,
    pub route_id: Option<&'a str>,
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
}

/// Clickstream item from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClickStreamItem {
    pub id: String,
    pub owner_id: Option<String>,
    pub creator_id: Option<String>,
    pub route_id: Option<String>,
    pub route_name: Option<String>,
    pub route_domain_name: Option<String>,
    pub workspace_id: Option<String>,
    pub created: String,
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
    pub session_first: Option<String>,
    pub session_clicks: Option<i64>,
    pub is_unique: Option<bool>,
    pub is_bot: Option<bool>,
}

/// Clickstream response from click-aggregator-api.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClickStreamResponse {
    pub items: Vec<ClickStreamItem>,
    pub total: i64,
    pub offset: u32,
    pub limit: u32,
    pub has_more: bool,
}

// ============================================================================
// Legacy DTOs for backwards compatibility with clickstream controller
// ============================================================================

/// Click statistics response (aggregated from daily/hourly stats).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClickStats {
    pub total_clicks: i64,
    pub unique_clicks: i64,
    pub qr_scans: i64,
}

/// Time series data point.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TimeSeriesPoint {
    pub timestamp: String,
    pub clicks: i64,
    pub unique_clicks: i64,
}

/// Geographic distribution.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GeoDistribution {
    pub country: String,
    pub clicks: i64,
    pub percentage: f64,
}

/// Device distribution.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeviceDistribution {
    pub device_type: String,
    pub clicks: i64,
    pub percentage: f64,
}

/// Browser distribution.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BrowserDistribution {
    pub browser: String,
    pub clicks: i64,
    pub percentage: f64,
}

/// Top routes by clicks.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TopRoute {
    pub route_id: String,
    pub link: String,
    pub clicks: i64,
}

impl ClickAggregatorClient {
    /// Create a new Click Aggregator client.
    pub fn new(settings: &ClickAggregatorSettings) -> anyhow::Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_millis(settings.timeout_ms))
            .build()?;

        Ok(Self {
            client,
            base_url: settings.base_url.clone(),
        })
    }

    // ========================================================================
    // Direct API methods (matching click-aggregator-api endpoints)
    // ========================================================================

    /// A conversion's events, newest first. Does not check access.
    pub async fn get_conversion_events(
        &self,
        workspace_id: uuid::Uuid,
        conversion_id: uuid::Uuid,
        limit: u32,
        offset: u32,
    ) -> anyhow::Result<ConversionLog> {
        let url = format!(
            "{}/v1/workspaces/{workspace_id}/conversions/{conversion_id}/events",
            self.base_url
        );
        let response = self
            .client
            .get(&url)
            .query(&[("limit", limit), ("offset", offset)])
            .send()
            .await?;
        self.handle_response(response).await
    }

    /// Get daily statistics.
    pub async fn get_daily_stats(
        &self,
        owner_id: Option<&str>,
        workspace_id: Option<&str>,
        route_id: Option<&str>,
        from_date: Option<NaiveDate>,
        to_date: Option<NaiveDate>,
    ) -> anyhow::Result<Vec<DailyStats>> {
        let mut url = format!("{}/v1/stats/daily", self.base_url);
        let mut params = Vec::new();

        if let Some(id) = owner_id {
            params.push(format!("owner_id={}", id));
        }
        if let Some(id) = workspace_id {
            params.push(format!("workspace_id={}", id));
        }
        if let Some(id) = route_id {
            params.push(format!("route_id={}", id));
        }
        if let Some(d) = from_date {
            params.push(format!("from_date={}", d.format("%Y-%m-%d")));
        }
        if let Some(d) = to_date {
            params.push(format!("to_date={}", d.format("%Y-%m-%d")));
        }

        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }

        let response = self.client.get(&url).send().await?;
        self.handle_response(response).await
    }

    /// Get hourly statistics.
    pub async fn get_hourly_stats(
        &self,
        owner_id: Option<&str>,
        workspace_id: Option<&str>,
        route_id: Option<&str>,
        from_hour: Option<DateTime<Utc>>,
        to_hour: Option<DateTime<Utc>>,
    ) -> anyhow::Result<Vec<HourlyStats>> {
        let mut url = format!("{}/v1/stats/hourly", self.base_url);
        let mut params = Vec::new();

        if let Some(id) = owner_id {
            params.push(format!("owner_id={}", id));
        }
        if let Some(id) = workspace_id {
            params.push(format!("workspace_id={}", id));
        }
        if let Some(id) = route_id {
            params.push(format!("route_id={}", id));
        }
        if let Some(dt) = from_hour {
            params.push(format!("from_hour={}", dt.format("%Y-%m-%dT%H:%M:%SZ")));
        }
        if let Some(dt) = to_hour {
            params.push(format!("to_hour={}", dt.format("%Y-%m-%dT%H:%M:%SZ")));
        }

        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }

        let response = self.client.get(&url).send().await?;
        self.handle_response(response).await
    }

    /// Get geographic statistics.
    pub async fn get_geographic_stats(
        &self,
        owner_id: Option<&str>,
        workspace_id: Option<&str>,
        route_id: Option<&str>,
        from_date: Option<NaiveDate>,
        to_date: Option<NaiveDate>,
    ) -> anyhow::Result<Vec<GeographicStats>> {
        let mut url = format!("{}/v1/stats/geographic", self.base_url);
        let mut params = Vec::new();

        if let Some(id) = owner_id {
            params.push(format!("owner_id={}", id));
        }
        if let Some(id) = workspace_id {
            params.push(format!("workspace_id={}", id));
        }
        if let Some(id) = route_id {
            params.push(format!("route_id={}", id));
        }
        if let Some(d) = from_date {
            params.push(format!("from_date={}", d.format("%Y-%m-%d")));
        }
        if let Some(d) = to_date {
            params.push(format!("to_date={}", d.format("%Y-%m-%d")));
        }

        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }

        let response = self.client.get(&url).send().await?;
        self.handle_response(response).await
    }

    /// Get device statistics.
    pub async fn get_device_stats(
        &self,
        owner_id: Option<&str>,
        workspace_id: Option<&str>,
        route_id: Option<&str>,
        from_date: Option<NaiveDate>,
        to_date: Option<NaiveDate>,
    ) -> anyhow::Result<Vec<DeviceStats>> {
        let mut url = format!("{}/v1/stats/devices", self.base_url);
        let mut params = Vec::new();

        if let Some(id) = owner_id {
            params.push(format!("owner_id={}", id));
        }
        if let Some(id) = workspace_id {
            params.push(format!("workspace_id={}", id));
        }
        if let Some(id) = route_id {
            params.push(format!("route_id={}", id));
        }
        if let Some(d) = from_date {
            params.push(format!("from_date={}", d.format("%Y-%m-%d")));
        }
        if let Some(d) = to_date {
            params.push(format!("to_date={}", d.format("%Y-%m-%d")));
        }

        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }

        let response = self.client.get(&url).send().await?;
        self.handle_response(response).await
    }

    /// Get browser statistics.
    pub async fn get_browser_stats(
        &self,
        owner_id: Option<&str>,
        workspace_id: Option<&str>,
        route_id: Option<&str>,
        from_date: Option<NaiveDate>,
        to_date: Option<NaiveDate>,
    ) -> anyhow::Result<Vec<BrowserStats>> {
        let mut url = format!("{}/v1/stats/browsers", self.base_url);
        let mut params = Vec::new();

        if let Some(id) = owner_id {
            params.push(format!("owner_id={}", id));
        }
        if let Some(id) = workspace_id {
            params.push(format!("workspace_id={}", id));
        }
        if let Some(id) = route_id {
            params.push(format!("route_id={}", id));
        }
        if let Some(d) = from_date {
            params.push(format!("from_date={}", d.format("%Y-%m-%d")));
        }
        if let Some(d) = to_date {
            params.push(format!("to_date={}", d.format("%Y-%m-%d")));
        }

        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }

        let response = self.client.get(&url).send().await?;
        self.handle_response(response).await
    }

    /// Get route performance statistics.
    pub async fn get_route_performance(
        &self,
        owner_id: Option<&str>,
        workspace_id: Option<&str>,
        route_ids: Option<&[Uuid]>,
        from_date: Option<NaiveDate>,
        to_date: Option<NaiveDate>,
        limit: Option<u32>,
    ) -> anyhow::Result<Vec<RoutePerformance>> {
        let mut url = format!("{}/v1/stats/route-performance", self.base_url);
        let mut params = Vec::new();

        if let Some(id) = owner_id {
            params.push(format!("owner_id={}", id));
        }
        if let Some(id) = workspace_id {
            params.push(format!("workspace_id={}", id));
        }
        if let Some(ids) = route_ids {
            let list: Vec<String> = ids.iter().map(Uuid::to_string).collect();
            params.push(format!("route_ids={}", list.join(",")));
        }
        if let Some(d) = from_date {
            params.push(format!("from_date={}", d.format("%Y-%m-%d")));
        }
        if let Some(d) = to_date {
            params.push(format!("to_date={}", d.format("%Y-%m-%d")));
        }
        if let Some(l) = limit {
            params.push(format!("limit={}", l));
        }

        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }

        let response = self.client.get(&url).send().await?;
        self.handle_response(response).await
    }

    /// GETs `/v1/stats/{path}` with the scope's filters and `extra`, every
    /// value encoded. `None` when the aggregator refuses the request (400).
    async fn scoped_stats<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        scope: StatsScope<'_>,
        extra: &[(&str, String)],
    ) -> anyhow::Result<Option<T>> {
        let mut query: Vec<(&str, String)> = Vec::new();
        let ids = [("owner_id", scope.owner_id), ("workspace_id", scope.workspace_id), ("route_id", scope.route_id)];
        for (name, value) in ids {
            if let Some(value) = value {
                query.push((name, value.to_string()));
            }
        }
        for (name, value) in [("from_date", scope.from_date), ("to_date", scope.to_date)] {
            if let Some(value) = value {
                query.push((name, value.format("%Y-%m-%d").to_string()));
            }
        }
        query.extend(extra.iter().cloned());
        let url = format!("{}/v1/stats/{path}", self.base_url);
        let response = self.client.get(&url).query(&query).send().await?;
        if response.status() == reqwest::StatusCode::BAD_REQUEST {
            return Ok(None);
        }
        self.handle_response(response).await.map(Some)
    }

    /// Totals of a whole period, with visitors counted once across it.
    pub async fn get_summary_stats(&self, scope: StatsScope<'_>) -> anyhow::Result<SummaryStats> {
        self.scoped_stats("summary", scope, &[])
            .await?
            .ok_or_else(|| anyhow::anyhow!("Click Aggregator API refused the summary request"))
    }

    /// Clicks per weekday and hour in time zone `tz`; `None` for a time zone
    /// the aggregator does not know.
    pub async fn get_activity_stats(&self, scope: StatsScope<'_>, tz: &str) -> anyhow::Result<Option<Vec<ActivityCell>>> {
        self.scoped_stats("activity", scope, &[("tz", tz.to_string())]).await
    }

    /// The `limit` largest traffic sources.
    pub async fn get_sources_stats(&self, scope: StatsScope<'_>, limit: Option<u32>) -> anyhow::Result<SourcesStats> {
        let extra: Vec<(&str, String)> = limit.map(|l| ("limit", l.to_string())).into_iter().collect();
        self.scoped_stats("sources", scope, &extra)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Click Aggregator API refused the sources request"))
    }

    /// Clicks per variant of conditional routes.
    pub async fn get_variants_stats(&self, scope: StatsScope<'_>) -> anyhow::Result<VariantsStats> {
        self.scoped_stats("variants", scope, &[])
            .await?
            .ok_or_else(|| anyhow::anyhow!("Click Aggregator API refused the variants request"))
    }

    /// Get top destinations.
    pub async fn get_top_destinations(
        &self,
        owner_id: Option<&str>,
        workspace_id: Option<&str>,
        route_id: Option<&str>,
        from_date: Option<NaiveDate>,
        to_date: Option<NaiveDate>,
        limit: Option<u32>,
    ) -> anyhow::Result<Vec<TopDestination>> {
        let mut url = format!("{}/v1/stats/top-destinations", self.base_url);
        let mut params = Vec::new();

        if let Some(id) = owner_id {
            params.push(format!("owner_id={}", id));
        }
        if let Some(id) = workspace_id {
            params.push(format!("workspace_id={}", id));
        }
        if let Some(id) = route_id {
            params.push(format!("route_id={}", id));
        }
        if let Some(d) = from_date {
            params.push(format!("from_date={}", d.format("%Y-%m-%d")));
        }
        if let Some(d) = to_date {
            params.push(format!("to_date={}", d.format("%Y-%m-%d")));
        }
        if let Some(l) = limit {
            params.push(format!("limit={}", l));
        }

        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }

        let response = self.client.get(&url).send().await?;
        self.handle_response(response).await
    }

    /// Get traffic type statistics.
    pub async fn get_traffic_type_stats(
        &self,
        owner_id: Option<&str>,
        workspace_id: Option<&str>,
        route_id: Option<&str>,
        from_hour: Option<DateTime<Utc>>,
        to_hour: Option<DateTime<Utc>>,
    ) -> anyhow::Result<Vec<TrafficTypeStats>> {
        let mut url = format!("{}/v1/stats/traffic-types", self.base_url);
        let mut params = Vec::new();

        if let Some(id) = owner_id {
            params.push(format!("owner_id={}", id));
        }
        if let Some(id) = workspace_id {
            params.push(format!("workspace_id={}", id));
        }
        if let Some(id) = route_id {
            params.push(format!("route_id={}", id));
        }
        if let Some(dt) = from_hour {
            params.push(format!("from_hour={}", dt.format("%Y-%m-%dT%H:%M:%SZ")));
        }
        if let Some(dt) = to_hour {
            params.push(format!("to_hour={}", dt.format("%Y-%m-%dT%H:%M:%SZ")));
        }

        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }

        let response = self.client.get(&url).send().await?;
        self.handle_response(response).await
    }

    /// Get raw clickstream data.
    pub async fn get_clickstream(
        &self,
        owner_id: Option<&str>,
        creator_id: Option<&str>,
        route_id: Option<&str>,
        workspace_id: Option<&str>,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> anyhow::Result<ClickStreamResponse> {
        let mut url = format!("{}/v1/clickstream", self.base_url);
        let mut params = Vec::new();

        if let Some(id) = owner_id {
            params.push(format!("owner_id={}", id));
        }
        if let Some(id) = creator_id {
            params.push(format!("creator_id={}", id));
        }
        if let Some(id) = route_id {
            params.push(format!("route_id={}", id));
        }
        if let Some(id) = workspace_id {
            params.push(format!("workspace_id={}", id));
        }
        if let Some(dt) = from {
            params.push(format!("created_from={}", dt.format("%Y-%m-%dT%H:%M:%SZ")));
        }
        if let Some(dt) = to {
            params.push(format!("created_to={}", dt.format("%Y-%m-%dT%H:%M:%SZ")));
        }
        if let Some(l) = limit {
            params.push(format!("limit={}", l));
        }
        if let Some(o) = offset {
            params.push(format!("offset={}", o));
        }

        if !params.is_empty() {
            url.push('?');
            url.push_str(&params.join("&"));
        }

        let response = self.client.get(&url).send().await?;
        self.handle_response(response).await
    }

    // ========================================================================
    // Legacy methods for backwards compatibility with clickstream controller
    // ========================================================================

    /// Get click statistics for a route (legacy method).
    pub async fn get_route_stats(
        &self,
        route_id: &str,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
    ) -> anyhow::Result<ClickStats> {
        let from_date = from.map(|dt| dt.date_naive());
        let to_date = to.map(|dt| dt.date_naive());

        let daily_stats = self
            .get_daily_stats(None, None, Some(route_id), from_date, to_date)
            .await?;

        let total_clicks: i64 = daily_stats.iter().map(|s| s.total_clicks).sum();
        let unique_clicks: i64 = daily_stats.iter().map(|s| s.unique_clicks).sum();

        // QR scans not available from daily stats, would need clickstream query
        Ok(ClickStats {
            total_clicks,
            unique_clicks,
            qr_scans: 0,
        })
    }

    /// Get time series data for a route (legacy method).
    pub async fn get_route_time_series(
        &self,
        route_id: &str,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        interval: &str,
    ) -> anyhow::Result<Vec<TimeSeriesPoint>> {
        match interval {
            "hour" => {
                let hourly = self
                    .get_hourly_stats(None, None, Some(route_id), Some(from), Some(to))
                    .await?;
                Ok(hourly
                    .into_iter()
                    .map(|h| TimeSeriesPoint {
                        timestamp: h.hour,
                        clicks: h.total_clicks,
                        unique_clicks: h.unique_clicks,
                    })
                    .collect())
            }
            _ => {
                let daily = self
                    .get_daily_stats(
                        None,
                        None,
                        Some(route_id),
                        Some(from.date_naive()),
                        Some(to.date_naive()),
                    )
                    .await?;
                Ok(daily
                    .into_iter()
                    .map(|d| TimeSeriesPoint {
                        timestamp: d.date,
                        clicks: d.total_clicks,
                        unique_clicks: d.unique_clicks,
                    })
                    .collect())
            }
        }
    }

    /// Get geographic distribution for a route (legacy method).
    pub async fn get_route_geo(
        &self,
        route_id: &str,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        limit: Option<i32>,
    ) -> anyhow::Result<Vec<GeoDistribution>> {
        let from_date = from.map(|dt| dt.date_naive());
        let to_date = to.map(|dt| dt.date_naive());

        let geo_stats = self
            .get_geographic_stats(None, None, Some(route_id), from_date, to_date)
            .await?;

        let total: i64 = geo_stats.iter().map(|g| g.total_clicks).sum();
        let mut result: Vec<GeoDistribution> = geo_stats
            .into_iter()
            .map(|g| GeoDistribution {
                country: g.country.unwrap_or_else(|| "Unknown".to_string()),
                clicks: g.total_clicks,
                percentage: if total > 0 {
                    (g.total_clicks as f64 / total as f64) * 100.0
                } else {
                    0.0
                },
            })
            .collect();

        if let Some(l) = limit {
            result.truncate(l as usize);
        }

        Ok(result)
    }

    /// Get device distribution for a route (legacy method).
    pub async fn get_route_devices(
        &self,
        route_id: &str,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
    ) -> anyhow::Result<Vec<DeviceDistribution>> {
        let from_date = from.map(|dt| dt.date_naive());
        let to_date = to.map(|dt| dt.date_naive());

        let device_stats = self
            .get_device_stats(None, None, Some(route_id), from_date, to_date)
            .await?;

        let total: i64 = device_stats.iter().map(|d| d.total_clicks).sum();
        Ok(device_stats
            .into_iter()
            .map(|d| DeviceDistribution {
                device_type: d.device_family.unwrap_or_else(|| "Unknown".to_string()),
                clicks: d.total_clicks,
                percentage: if total > 0 {
                    (d.total_clicks as f64 / total as f64) * 100.0
                } else {
                    0.0
                },
            })
            .collect())
    }

    /// Get browser distribution for a route (legacy method).
    pub async fn get_route_browsers(
        &self,
        route_id: &str,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
    ) -> anyhow::Result<Vec<BrowserDistribution>> {
        let from_date = from.map(|dt| dt.date_naive());
        let to_date = to.map(|dt| dt.date_naive());

        let browser_stats = self
            .get_browser_stats(None, None, Some(route_id), from_date, to_date)
            .await?;

        let total: i64 = browser_stats.iter().map(|b| b.total_clicks).sum();
        Ok(browser_stats
            .into_iter()
            .map(|b| BrowserDistribution {
                browser: b.user_agent_family.unwrap_or_else(|| "Unknown".to_string()),
                clicks: b.total_clicks,
                percentage: if total > 0 {
                    (b.total_clicks as f64 / total as f64) * 100.0
                } else {
                    0.0
                },
            })
            .collect())
    }

    /// Get workspace statistics (legacy method).
    pub async fn get_workspace_stats(
        &self,
        workspace_id: &str,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
    ) -> anyhow::Result<ClickStats> {
        // Workspace stats require querying clickstream with workspace_id filter
        let response = self
            .get_clickstream(
                None,
                None,
                None,
                Some(workspace_id),
                from,
                to,
                Some(1),
                None,
            )
            .await?;

        // For now return total from clickstream count
        Ok(ClickStats {
            total_clicks: response.total,
            unique_clicks: response.total, // Would need distinct counting
            qr_scans: 0,
        })
    }

    /// Get top routes for workspace (legacy method).
    /// With `route_ids`, returns clicks for those routes only; routes without
    /// clicks in the period are absent.
    pub async fn get_workspace_top_routes(
        &self,
        workspace_id: &str,
        route_ids: Option<&[Uuid]>,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        limit: Option<i32>,
    ) -> anyhow::Result<Vec<TopRoute>> {
        let from_date = from.map(|dt| dt.date_naive());
        let to_date = to.map(|dt| dt.date_naive());

        let performance = self
            .get_route_performance(None, Some(workspace_id), route_ids, from_date, to_date, limit.map(|l| l as u32))
            .await?;

        Ok(performance
            .into_iter()
            .map(|p| TopRoute {
                route_id: p.route_id,
                link: p.route_name.unwrap_or_default(),
                clicks: p.total_clicks,
            })
            .collect())
    }

    /// Health check.
    pub async fn health_check(&self) -> anyhow::Result<bool> {
        let url = format!("{}/public/health", self.base_url);
        let response = self.client.get(&url).send().await?;
        Ok(response.status().is_success())
    }

    // ========================================================================
    // Helper methods
    // ========================================================================

    async fn handle_response<T: for<'de> Deserialize<'de>>(
        &self,
        response: reqwest::Response,
    ) -> anyhow::Result<T> {
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Click Aggregator API error: {} - {}", status, body);
        }
        Ok(response.json().await?)
    }
}

#[async_trait::async_trait]
impl crate::domain::traits::ConversionStatsSource for ClickAggregatorClient {
    async fn conversion_stats(
        &self,
        workspace_id: uuid::Uuid,
        conversion_id: uuid::Uuid,
        kind: &str,
        request: &serde_json::Value,
    ) -> anyhow::Result<serde_json::Value> {
        let url = format!(
            "{}/v1/workspaces/{workspace_id}/conversions/{conversion_id}/stats/{kind}",
            self.base_url
        );
        let response = self.client.post(&url).json(request).send().await?;
        self.handle_response(response).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn test_client(base_url: String) -> ClickAggregatorClient {
        ClickAggregatorClient::new(&ClickAggregatorSettings { base_url, timeout_ms: 5000 }).unwrap()
    }

    fn sample_daily_stats() -> Vec<DailyStats> {
        vec![DailyStats {
            date: "2024-01-01".to_string(),
            total_clicks: 10,
            unique_clicks: 8,
            bot_clicks: 1,
            human_clicks: 9,
            unique_ips: 7,
        }]
    }

    #[tokio::test]
    async fn test_get_conversion_events_asks_for_the_workspace_and_page() {
        let server = MockServer::start().await;
        let (workspace, conversion) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        Mock::given(method("GET"))
            .and(path(format!("/v1/workspaces/{workspace}/conversions/{conversion}/events")))
            .and(query_param("limit", "20"))
            .and(query_param("offset", "40"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "items": [], "has_more": true
            })))
            .expect(1)
            .mount(&server)
            .await;

        let log = test_client(server.uri())
            .get_conversion_events(workspace, conversion, 20, 40)
            .await
            .unwrap();
        assert!(log.has_more);
    }

    #[tokio::test]
    async fn test_get_daily_stats_builds_query_params_and_parses_response() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/stats/daily"))
            .and(query_param("owner_id", "owner-1"))
            .and(query_param("from_date", "2024-01-01"))
            .respond_with(ResponseTemplate::new(200).set_body_json(sample_daily_stats()))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let stats = client
            .get_daily_stats(
                Some("owner-1"),
                None,
                None,
                Some(NaiveDate::from_ymd_opt(2024, 1, 1).unwrap()),
                None,
            )
            .await
            .unwrap();

        assert_eq!(stats.len(), 1);
        assert_eq!(stats[0].total_clicks, 10);
    }

    #[tokio::test]
    async fn test_get_daily_stats_omits_query_string_when_no_filters() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/stats/daily"))
            .respond_with(ResponseTemplate::new(200).set_body_json(Vec::<DailyStats>::new()))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let stats = client.get_daily_stats(None, None, None, None, None).await.unwrap();
        assert!(stats.is_empty());
    }

    fn route_week() -> StatsScope<'static> {
        StatsScope {
            owner_id: None,
            workspace_id: Some("ws-1"),
            route_id: Some("r-1"),
            from_date: NaiveDate::from_ymd_opt(2026, 12, 1),
            to_date: NaiveDate::from_ymd_opt(2026, 12, 7),
        }
    }

    /// Mounts `path`, expecting the scope of `route_week` and `extra`.
    async fn expect_scoped(server: &MockServer, stats_path: &str, extra: &[(&str, &str)], body: serde_json::Value) {
        let mut mock = Mock::given(method("GET"))
            .and(path(format!("/v1/stats/{stats_path}")))
            .and(query_param("workspace_id", "ws-1"))
            .and(query_param("route_id", "r-1"))
            .and(query_param("from_date", "2026-12-01"))
            .and(query_param("to_date", "2026-12-07"));
        for (name, value) in extra {
            mock = mock.and(query_param(*name, *value));
        }
        mock.respond_with(ResponseTemplate::new(200).set_body_json(body)).expect(1).mount(server).await;
    }

    #[tokio::test]
    async fn test_new_stats_reach_their_paths_with_the_scope() {
        let server = MockServer::start().await;
        expect_scoped(&server, "summary", &[], serde_json::json!({
            "total_clicks": 7, "unique_clicks": 7, "bot_clicks": 0, "human_clicks": 7, "visitors": 1
        })).await;
        expect_scoped(&server, "activity", &[("tz", "Etc/GMT+5")], serde_json::json!([
            {"weekday": 1, "hour": 9, "total_clicks": 3, "unique_clicks": 2}
        ])).await;
        expect_scoped(&server, "sources", &[("limit", "10")], serde_json::json!({
            "sources": [{"source": "_direct", "total_clicks": 30, "unique_clicks": 30, "unique_ips": 9}],
            "recorded_clicks": 30, "not_recorded": 40, "recorded_since": "2026-12-03"
        })).await;
        expect_scoped(&server, "variants", &[], serde_json::json!({
            "variants": [{"variant": "cond-0", "total_clicks": 600, "unique_clicks": 500, "unique_ips": 400}],
            "no_variant": 50, "not_recorded": 20, "recorded_since": null
        })).await;

        let client = test_client(server.uri());
        let summary = client.get_summary_stats(route_week()).await.unwrap();
        assert_eq!((summary.total_clicks, summary.visitors), (7, 1));
        // A '+' in a time zone must arrive as '+', not as a space
        let cells = client.get_activity_stats(route_week(), "Etc/GMT+5").await.unwrap().unwrap();
        assert_eq!((cells[0].weekday, cells[0].hour), (1, 9));
        let sources = client.get_sources_stats(route_week(), Some(10)).await.unwrap();
        assert_eq!((sources.sources[0].source.as_str(), sources.not_recorded), ("_direct", 40));
        let variants = client.get_variants_stats(route_week()).await.unwrap();
        assert_eq!((variants.variants[0].total_clicks, variants.no_variant, variants.recorded_since), (600, 50, None));
    }

    #[tokio::test]
    async fn test_unknown_time_zone_is_none_and_other_failures_are_errors() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/stats/activity"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({"error": "Unknown time zone"})))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/v1/stats/summary"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        assert!(client.get_activity_stats(route_week(), "Nowhere/Fake").await.unwrap().is_none());
        assert!(client.get_summary_stats(route_week()).await.is_err());
    }

    #[tokio::test]
    async fn test_handle_response_surfaces_status_and_body_on_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(500).set_body_string("db unavailable"))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let err = client.get_daily_stats(None, None, None, None, None).await.unwrap_err();
        assert!(err.to_string().contains("500"));
        assert!(err.to_string().contains("db unavailable"));
    }

    #[tokio::test]
    async fn test_get_workspace_top_routes_maps_route_performance_into_top_routes() {
        let server = MockServer::start().await;
        let performance = vec![RoutePerformance {
            route_id: "r1".to_string(),
            route_name: Some("abc123".to_string()),
            route_domain_name: Some("example.com".to_string()),
            total_clicks: 42,
            unique_visitors: 30,
            bot_clicks: 2,
            human_clicks: 40,
            countries_reached: 5,
            device_types: 3,
        }];
        Mock::given(method("GET"))
            .and(path("/v1/stats/route-performance"))
            .and(query_param("workspace_id", "ws-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(&performance))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let top_routes = client
            .get_workspace_top_routes("ws-1", None, None, None, None)
            .await
            .unwrap();

        assert_eq!(top_routes.len(), 1);
        assert_eq!(top_routes[0].route_id, "r1");
        assert_eq!(top_routes[0].link, "abc123");
        assert_eq!(top_routes[0].clicks, 42);
    }

    #[tokio::test]
    async fn test_get_workspace_top_routes_sends_route_ids() {
        let server = MockServer::start().await;
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        Mock::given(method("GET"))
            .and(path("/v1/stats/route-performance"))
            .and(query_param("workspace_id", "ws-1"))
            .and(query_param("route_ids", format!("{a},{b}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(Vec::<RoutePerformance>::new()))
            .expect(1)
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        let top_routes = client
            .get_workspace_top_routes("ws-1", Some(&[a, b]), None, None, None)
            .await
            .unwrap();
        assert!(top_routes.is_empty());
    }

    #[tokio::test]
    async fn test_health_check_reflects_response_status() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/public/health"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let client = test_client(server.uri());
        assert!(client.health_check().await.unwrap());
    }
}
