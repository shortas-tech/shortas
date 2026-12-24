use anyhow::{Context, Result};
use clap::Parser;
use click_aggregator::{core::metrics::METRICS, Settings};
use shortas_stream::{metrics_server, Tasks};
use tokio::signal::unix::{signal, SignalKind};
use tokio_util::sync::CancellationToken;

#[derive(Parser, Debug)]
#[command(version)]
pub struct Args {
    #[arg(short, long, default_value_t = String::from("production"), env("APP_RUN_MODE"))]
    pub run_mode: String,
    #[arg(short, long, default_value_t = String::from("./config"), env("APP_CONFIG_PATH"))]
    pub config_path: String,
}

fn init_tracing() {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    let loki_url = std::env::var("LOKI_URL").unwrap_or_else(|_| "http://loki:3100".to_string());
    let loki = url::Url::parse(&loki_url).ok().and_then(|url| {
        tracing_loki::builder()
            .label("service", "click-aggregator")
            .ok()
            .and_then(|b| b.build_url(url).ok())
    });
    let registry = tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer());
    match loki {
        Some((layer, task)) => {
            registry.with(layer).init();
            tokio::spawn(task);
        }
        None => {
            registry.init();
            eprintln!("click-aggregator: Failed to initialize Loki logging");
        }
    }
}

/// Cancels `token` on SIGTERM or SIGINT.
fn cancel_on_signals(token: CancellationToken) -> Result<()> {
    let mut term = signal(SignalKind::terminate())?;
    let mut int = signal(SignalKind::interrupt())?;
    tokio::spawn(async move {
        tokio::select! {
            _ = term.recv() => {},
            _ = int.recv() => {},
        }
        tracing::info!("Shutting down");
        token.cancel();
    });
    Ok(())
}

/// Runs until a signal, or until any task stops, which is an error.
#[tokio::main]
async fn main() -> Result<()> {
    shortas_common::install_crypto_provider();
    dotenv::from_filename("./click-aggregator/.env").ok();
    init_tracing();

    let args = Args::parse();
    let settings = Settings::new(Some(&args.run_mode), Some(&args.config_path)).context("loading settings")?;
    let port = std::env::var("METRICS_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(9090);
    // Registered now, so the counters read 0 before the first click.
    lazy_static::initialize(&METRICS);
    lazy_static::initialize(&click_aggregator::storer::INSERT_RETRIES);

    let token = CancellationToken::new();
    cancel_on_signals(token.clone())?;

    let mut tasks = Tasks::default();
    let metrics_token = token.clone();
    tasks.spawn("metrics", async move {
        if let Err(e) = metrics_server::serve(port, metrics_token).await {
            tracing::error!("Metrics server failed: {e:#}");
        }
    });
    click_aggregator::spawn(&settings, &token, &mut tasks)?;

    let result = tasks.supervise(&token).await;
    if let Err(e) = &result {
        tracing::error!("Click aggregation stopped: {e:#}");
    }
    result
}
