//! billing-sync: re-syncs open Polar subscriptions on an interval, in case a
//! webhook was missed. Uses the same sync as `api`'s webhook. Exits at once
//! when billing is not configured.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use clap::Parser;
use shortas_common::shutdown;
use sqlx::postgres::PgPoolOptions;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use api::application::services::BillingService;
use api::infrastructure::http_clients::PolarClient;
use api::infrastructure::repositories::{PgPlanRepository, PgSubscriptionRepository};
use api::settings::Settings;

mod worker;

/// Must be set on AWS.
const REQUIRED_ON_AWS: &[&str] = &[
    "database.host",
    "database.username",
    "database.password",
    "database.database",
];

#[derive(Parser, Debug)]
#[command(version)]
pub struct Args {
    #[arg(short, long, default_value_t = String::from("development"), env("APP_RUN_MODE"))]
    pub run_mode: String,
    #[arg(short, long, default_value_t = String::from("./config"), env("APP_CONFIG_PATH"))]
    pub config_path: String,
    /// Seconds between runs (default: daily).
    #[arg(long, default_value_t = 86_400, env("BILLING_SYNC_INTERVAL_SECS"))]
    pub interval_secs: u64,
    /// Run once and exit.
    #[arg(long, default_value_t = false)]
    pub once: bool,
}

fn init_tracing() {
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let fmt_layer = tracing_subscriber::fmt::layer().with_target(true);
    let loki = std::env::var("LOKI_URL").ok().and_then(|u| url::Url::parse(&u).ok()).and_then(|url| {
        tracing_loki::builder().label("service", "billing-sync").ok().and_then(|b| b.build_url(url).ok())
    });
    match loki {
        Some((loki_layer, loki_task)) => {
            tracing_subscriber::registry().with(env_filter).with(fmt_layer).with(loki_layer).init();
            tokio::spawn(loki_task);
        }
        None => tracing_subscriber::registry().with(env_filter).with(fmt_layer).init(),
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    shortas_common::install_crypto_provider();
    dotenv::from_filename("./.env").ok();
    init_tracing();
    info!("Starting billing-sync v{}", env!("CARGO_PKG_VERSION"));

    let stop = shutdown::on_signal()?;
    let args = Args::parse();
    // Only `database` and `billing` are read here; the API's other checks
    // (such as the domain TXT secret) don't apply.
    let settings = Settings::load_unvalidated(Some(&args.run_mode), Some(&args.config_path), REQUIRED_ON_AWS)?;
    settings.validate_billing()?;
    let Some(polar) = settings.billing.polar.clone() else {
        info!("Billing is not configured (no billing.polar); nothing to sync");
        return Ok(());
    };

    let pool = PgPoolOptions::new()
        .max_connections(settings.database.max_connections)
        .connect(&settings.database.connection_string())
        .await?;
    let subscriptions = Arc::new(PgSubscriptionRepository::new(pool.clone()));
    let plans = Arc::new(PgPlanRepository::new(pool));
    let billing =
        BillingService::new(Arc::new(PolarClient::new(&polar)?), subscriptions.clone(), plans, polar.products.clone())
            .await?;

    let interval = Duration::from_secs(args.interval_secs.max(60));
    while !stop.is_cancelled() {
        let pass = worker::run_once(&billing, subscriptions.as_ref(), &stop);
        if let Some(result) = shutdown::finish_within(settings.shutdown.work(), &stop, pass).await {
            result?;
        }
        if args.once {
            break;
        }
        stop.run_until_cancelled(tokio::time::sleep(interval)).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_aws_profile_needs_only_its_required_settings() {
        let config = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        shortas_common::aws::testing::check_profile(config, "APP", REQUIRED_ON_AWS, Settings::from_config);
    }
}
