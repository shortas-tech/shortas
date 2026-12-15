use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use clickhouse::{Client, Row};
use serde::{Deserialize, Serialize};
use settings::ClickStreamStoreConfig;

use crate::core::ClickStreamItem;

pub mod settings;

/// Longest an INSERT may take before it is abandoned and tried again.
const INSERT_TIMEOUT: Duration = Duration::from_secs(30);

/// Writes clicks to ClickHouse, one INSERT per batch. Each INSERT is ended
/// before returning, so none is left open for ClickHouse to abandon.
#[derive(Clone)]
pub struct ClickhouseClickStreamStore {
    client: Client,
    table: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct ClickStreamItemRow {
    pub id: String,
    pub owner_id: String,
    pub creator_id: String,
    pub route_id: String,
    pub workspace_id: String,
    #[serde(with = "clickhouse::serde::chrono::datetime64::millis")]
    pub created: DateTime<Utc>,
    pub dest: String,
    pub ip: String,
    // Geographic fields - non-nullable with default "_unknown"
    pub continent: String,
    pub country: String,
    pub location: String,
    // OS fields - non-nullable with default "_unknown"
    pub os_family: String,
    pub os_version: String,
    // User agent fields - non-nullable with default "_unknown"
    pub user_agent_family: String,
    pub user_agent_version: String,
    // Device fields - non-nullable with default "_unknown"
    pub device_brand: String,
    pub device_family: String,
    pub device_model: String,
    // Session fields - non-nullable with defaults
    #[serde(with = "clickhouse::serde::chrono::datetime64::millis")]
    pub session_first: DateTime<Utc>,
    pub session_clicks: u64,
    pub is_unique: u8,
    pub is_bot: u8,
    pub is_trackable: u8,
    // Source and variant: "_unrecorded" when an earlier service did not
    // record them (see migration 004)
    pub referrer_host: String,
    pub in_app: String,
    pub variant: String,
}

impl Row for ClickStreamItemRow {
    const COLUMN_NAMES: &'static [&'static str] = &[
        "id",
        "owner_id",
        "creator_id",
        "route_id",
        "workspace_id",
        "created",
        "dest",
        "ip",
        "continent",
        "country",
        "location",
        "os_family",
        "os_version",
        "user_agent_family",
        "user_agent_version",
        "device_brand",
        "device_family",
        "device_model",
        "session_first",
        "session_clicks",
        "is_unique",
        "is_bot",
        "is_trackable",
        "referrer_host",
        "in_app",
        "variant",
    ];
}

impl ClickhouseClickStreamStore {
    pub fn new(settings: &ClickStreamStoreConfig) -> Self {
        let mut client = Client::default()
            .with_url(&settings.url)
            .with_database(&settings.database);
        if let Some(user) = &settings.user {
            client = client.with_user(user);
        }
        if let Some(password) = &settings.password {
            client = client.with_password(password);
        }
        Self {
            client,
            table: settings.table.clone(),
        }
    }

    /// Stores `rows` in one INSERT. If this fails, none or all of them may be
    /// stored.
    pub async fn insert(&self, rows: &[ClickStreamItemRow]) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        tokio::time::timeout(INSERT_TIMEOUT, async {
            let mut insert = self.client.insert::<ClickStreamItemRow>(&self.table)?;
            for row in rows {
                insert.write(row).await?;
            }
            insert.end().await
        })
        .await
        .context("the insert timed out")?
        .context("the insert failed")
    }
}

/// The row of a click, or `None` when a required field is empty.
pub fn row(click: ClickStreamItem) -> Option<ClickStreamItemRow> {
    const UNKNOWN: &str = "_unknown";
    const UNRECORDED: &str = "_unrecorded";
    let unknown = |value: Option<String>| value.unwrap_or_else(|| UNKNOWN.to_string());
    let unrecorded = |value: Option<String>| value.unwrap_or_else(|| UNRECORDED.to_string());
    let required = [
        &click.id, &click.owner_id, &click.creator_id, &click.route_id,
        &click.workspace_id, &click.dest, &click.ip,
    ];
    if required.iter().any(|field| field.is_empty()) {
        tracing::warn!(
            id = %click.id, owner_id = %click.owner_id, creator_id = %click.creator_id,
            route_id = %click.route_id, workspace_id = %click.workspace_id,
            dest = %click.dest, ip = %click.ip,
            "Skipping a click with missing required fields"
        );
        return None;
    }
    let epoch = DateTime::from_timestamp(0, 0).unwrap();
    Some(ClickStreamItemRow {
        id: click.id,
        owner_id: click.owner_id,
        creator_id: click.creator_id,
        route_id: click.route_id,
        workspace_id: click.workspace_id,
        created: click.created,
        dest: click.dest,
        ip: click.ip,
        continent: unknown(click.continent),
        country: unknown(click.country),
        location: unknown(click.location),
        os_family: unknown(click.os_family),
        os_version: unknown(click.os_version),
        user_agent_family: unknown(click.user_agent_family),
        user_agent_version: unknown(click.user_agent_version),
        device_brand: unknown(click.device_brand),
        device_family: unknown(click.device_family),
        device_model: unknown(click.device_model),
        session_first: click.session_first.unwrap_or(epoch),
        session_clicks: click.session_clicks.unwrap_or(0) as u64,
        is_unique: click.is_unique.into(),
        is_bot: click.is_bot.into(),
        is_trackable: click.is_trackable.into(),
        referrer_host: unrecorded(click.referrer_host),
        in_app: unrecorded(click.in_app),
        variant: unrecorded(click.variant),
    })
}

/// Needs ClickHouse with the migrations applied:
/// `CLICKS_CLICKHOUSE_URL`, `_USER`, `_PASSWORD` and `_DATABASE`.
/// Run with `cargo test -p click-aggregator -- --ignored`.
#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (ClickhouseClickStreamStore, Client) {
        let var = |name: &str| std::env::var(format!("CLICKS_CLICKHOUSE_{name}")).unwrap();
        let settings = ClickStreamStoreConfig {
            url: var("URL"),
            database: var("DATABASE"),
            table: "click_stream".into(),
            user: Some(var("USER")),
            password: Some(var("PASSWORD")),
        };
        let client = Client::default()
            .with_url(&settings.url)
            .with_database(&settings.database)
            .with_user(var("USER"))
            .with_password(var("PASSWORD"));
        (ClickhouseClickStreamStore::new(&settings), client)
    }

    /// A full batch is stored in one INSERT, and every aggregate table counts it.
    #[tokio::test]
    #[ignore]
    async fn a_full_batch_is_stored_and_aggregated() {
        let (store, client) = store();
        let workspace = format!("w-{}", Utc::now().timestamp_nanos_opt().unwrap());
        let rows: Vec<ClickStreamItemRow> = (0..20_000u32)
            .map(|n| ClickStreamItemRow {
                id: format!("{workspace}-{n}"),
                owner_id: "o".into(),
                creator_id: "c".into(),
                route_id: format!("r{}", n % 4),
                workspace_id: workspace.clone(),
                created: Utc::now() - chrono::Duration::days(i64::from(n % 3)),
                dest: "https://example.com".into(),
                // 200 x 7 = 1,400 distinct addresses
                ip: format!("10.0.{}.{}", n % 200, n % 7),
                continent: "EU".into(),
                country: if n % 2 == 0 { "DE" } else { "_unknown" }.into(),
                location: "Berlin".into(),
                os_family: "iOS".into(),
                os_version: "17".into(),
                user_agent_family: "Safari".into(),
                user_agent_version: "17".into(),
                device_brand: "Apple".into(),
                device_family: "iPhone".into(),
                device_model: "iPhone".into(),
                session_first: Utc::now(),
                session_clicks: 1,
                is_unique: u8::from(n % 5 == 0),
                is_bot: u8::from(n % 10 == 0),
                is_trackable: u8::from(n % 4 == 0),
                referrer_host: if n % 2 == 0 { "news.example.com" } else { "" }.into(),
                in_app: String::new(),
                variant: if n % 4 < 2 { "r-a" } else { "" }.into(),
            })
            .collect();
        store.insert(&rows).await.unwrap();

        let count = |sql: &'static str| {
            let client = client.clone();
            let workspace = workspace.clone();
            async move { client.query(sql).bind(workspace).fetch_one::<u64>().await.unwrap() }
        };
        assert_eq!(count("SELECT count() FROM click_stream WHERE workspace_id = ?").await, 20_000);
        assert_eq!(count("SELECT sum(total_clicks) FROM clicks_daily WHERE workspace_id = ?").await, 20_000);
        assert_eq!(count("SELECT sum(total_clicks) FROM clicks_hourly WHERE workspace_id = ?").await, 20_000);
        assert_eq!(count("SELECT sum(total_clicks) FROM clicks_geo_daily WHERE workspace_id = ?").await, 10_000);
        assert_eq!(count("SELECT sum(clicks) FROM trackable_clicks_daily WHERE workspace_id = ?").await, 5_000);
        assert_eq!(
            count("SELECT uniqCombinedMerge(unique_ips) FROM clicks_daily WHERE workspace_id = ?").await,
            1_400
        );
        assert_eq!(count("SELECT sum(total_clicks) FROM clicks_sources_daily WHERE workspace_id = ?").await, 20_000);
        // Plain-route clicks are kept under variant ''
        assert_eq!(count("SELECT sum(total_clicks) FROM clicks_variants_daily WHERE workspace_id = ?").await, 20_000);
        assert_eq!(
            count("SELECT sum(total_clicks) FROM clicks_variants_daily WHERE workspace_id = ? AND variant != ''").await,
            10_000
        );
        assert_eq!(
            count("SELECT sum(clicks) FROM trackable_clicks_variant_daily WHERE workspace_id = ?").await,
            5_000
        );
    }

    /// The source and variant a click carries are stored as given, and a click
    /// from services that did not record them is stored as not recorded.
    #[tokio::test]
    #[ignore]
    async fn source_and_variant_are_stored() {
        let (store, client) = store();
        let workspace = format!("w-{}", Utc::now().timestamp_nanos_opt().unwrap());
        let click = |id: &str, referrer: Option<&str>, app: Option<&str>, variant: Option<&str>| {
            row(ClickStreamItem {
                id: format!("{workspace}-{id}"),
                owner_id: "o".into(),
                creator_id: "c".into(),
                route_id: "r".into(),
                workspace_id: workspace.clone(),
                created: Utc::now(),
                dest: "https://example.com".into(),
                ip: "10.0.0.1".into(),
                referrer_host: referrer.map(Into::into),
                in_app: app.map(Into::into),
                variant: variant.map(Into::into),
                ..Default::default()
            })
            .unwrap()
        };
        store
            .insert(&[
                click("referred", Some("news.example.com"), Some(""), Some("r-b")),
                click("direct", Some(""), Some("instagram"), Some("")),
                click("old", None, None, None),
            ])
            .await
            .unwrap();

        #[derive(Row, Deserialize)]
        struct Stored {
            id: String,
            referrer_host: String,
            in_app: String,
            variant: String,
        }
        let mut stored = client
            .query("SELECT ?fields FROM click_stream WHERE workspace_id = ? ORDER BY id")
            .bind(&workspace)
            .fetch_all::<Stored>()
            .await
            .unwrap();
        stored.iter_mut().for_each(|s| s.id = s.id.replace(&format!("{workspace}-"), ""));
        let stored: Vec<_> = stored
            .into_iter()
            .map(|s| (s.id, s.referrer_host, s.in_app, s.variant))
            .collect();
        let owned = |a: &str, b: &str, c: &str, d: &str| (a.into(), b.into(), c.into(), d.into());
        assert_eq!(
            stored,
            vec![
                owned("direct", "", "instagram", ""),
                owned("old", "_unrecorded", "_unrecorded", "_unrecorded"),
                owned("referred", "news.example.com", "", "r-b"),
            ]
        );
    }
}
