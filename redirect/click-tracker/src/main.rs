use std::{thread::available_parallelism, time::Duration};

use anyhow::{Context, Result};

use clap::Parser;
use click_tracker::{
    Settings,
    adapters::{
        aws::user_settings_store::DynamoUserSettingsStore,
        mongodb::user_settings_store::MongodbUserSettingsStore,
        rabbitmq::consumer,
        ClickAggsRegistrarType, LocationDetectorType, SessionDetectorType,
        UserAgentDetectorType, UserSettingsCacheType,
        fluvio::FluvioClickAggsRegistrar,
        kinesis::KinesisClickAggsRegistrar,
        geo_ip::geo_ip_location_detector::GeoIPLocationDetector,
        moka::user_settings_cache::MokaUserSettingsCache,
        redis::session_detector::RedisSessionDetector,
        uaparser::user_agent_detector::UAParserUserAgentDetector,
    },
    core::pipe::modules::clicks::{
        ClickModules, aggregate::AggregateModule, init::InitModule,
        location::EnrichLocationModule, session::EnrichSessionModule,
        user_agent::EnrichUserAgentModule,
    },
    metrics,
    tracker::Tracker,
};
use shortas_stream::{Counters, ReaderConfig, Tasks, metrics_server};
use tokio::signal::unix::{SignalKind, signal};
use tokio_util::sync::CancellationToken;

/// Most hits in a batch, and so the most a crash can publish twice.
const MAX_BATCH: usize = 1_000;
/// Longest a hit waits for others before its batch is tracked.
const BATCH_TIME: Duration = Duration::from_millis(500);

#[derive(Parser, Debug)]
#[command(version)]
pub struct Args {
    #[arg(short, long, default_value_t = String::from("production"), env("APP_RUN_MODE"))]
    pub run_mode: String,
    #[arg(short, long, default_value_t = String::from("./config"), env("APP_CONFIG_PATH"))]
    pub config_path: String,
}

async fn init_modules(settings: &Settings, registrar: ClickAggsRegistrarType) -> Result<Vec<ClickModules>> {
    let location = EnrichLocationModule::new(LocationDetectorType::GeoIP(
        GeoIPLocationDetector::new(&settings.geo_ip)?,
    ));
    let session = EnrichSessionModule::new(SessionDetectorType::Redis(
        RedisSessionDetector::new(&settings.redis).await?,
    ));
    let user_agent = EnrichUserAgentModule::new(UserAgentDetectorType::UAParser(
        UAParserUserAgentDetector::new(settings.uaparser.yaml.as_str()),
    ));
    Ok(vec![
        ClickModules::Init(InitModule),
        ClickModules::Location(location),
        ClickModules::Session(session),
        ClickModules::UserAgent(user_agent),
        ClickModules::Aggregate(AggregateModule::new(registrar)),
    ])
}

async fn load_aws_config(settings: &click_tracker::adapters::aws::settings::AWS) -> aws_config::SdkConfig {
    let mut shared_config = aws_config::defaults(aws_config::BehaviorVersion::latest());

    if settings.local {
        let endpoint = settings
            .localstack_endpoint
            .clone()
            .unwrap_or_else(|| "http://localhost:4566".to_string());
        shared_config = shared_config.endpoint_url(endpoint);
    }

    shared_config.load().await
}

async fn init_user_settings_cache_for_rabbitmq(
    settings: &Settings,
    run_mode: &str,
) -> Option<UserSettingsCacheType> {
    let _rmq = settings.rabbitmq.as_ref()?;

    // AWS run modes (aws, aws-dev) use DynamoDB; everything else uses MongoDB.
    let store_type = if run_mode.starts_with("aws") {
        let aws_config = load_aws_config(&settings.aws).await;
        let store = DynamoUserSettingsStore::new(&aws_config, settings.aws.dynamo.user_settings_table.clone());
        click_tracker::adapters::UserSettingsStoreType::Dynamo(store)
    } else {
        let mongodb = settings.mongodb.as_ref().expect("missing [mongodb] settings");
        let store = MongodbUserSettingsStore::new(mongodb).await;
        click_tracker::adapters::UserSettingsStoreType::Mongodb(store)
    };

    let cache = MokaUserSettingsCache::new(store_type, settings.moka.user_settings_cache.clone());
    Some(UserSettingsCacheType::Moka(cache))
}

fn init_tracing() {
    use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    let loki_url = std::env::var("LOKI_URL").unwrap_or_else(|_| "http://loki:3100".to_string());
    let loki = url::Url::parse(&loki_url).ok().and_then(|url| {
        tracing_loki::builder()
            .label("service", "click-tracker")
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
            eprintln!("click-tracker: Failed to initialize Loki logging");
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
    dotenv::from_filename("./.env").ok();
    init_tracing();
    // Several are compiled in, so the one for Redis over TLS must be chosen.
    let _ = rustls::crypto::ring::default_provider().install_default();

    let args = Args::parse();
    let settings = Settings::new(Some(args.run_mode.as_str()), Some(args.config_path.as_str()))
        .context("loading settings")?;
    let port = std::env::var("METRICS_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(9093);
    metrics::init();

    let token = CancellationToken::new();
    cancel_on_signals(token.clone())?;

    if let (Some(rmq), Some(user_settings_cache)) = (
        settings.rabbitmq.as_ref(),
        init_user_settings_cache_for_rabbitmq(&settings, args.run_mode.as_str()).await,
    ) {
        consumer::start_user_settings_cache_invalidation_consumer(rmq.clone(), user_settings_cache);
    } else if settings.rabbitmq.is_some() {
        tracing::warn!("RabbitMQ configured but user settings cache init skipped");
    }

    let registrar = if settings.event_stream.is_kinesis() {
        let stream = &settings.event_stream.kinesis.click_stream;
        ClickAggsRegistrarType::Kinesis(KinesisClickAggsRegistrar::new(stream, token.clone()).await)
    } else {
        let click_aggs = &settings.fluvio()?.click_aggs;
        ClickAggsRegistrarType::Fluvio(FluvioClickAggsRegistrar::new(click_aggs, token.clone()).await?)
    };
    let modules = init_modules(&settings, registrar.clone()).await?;
    let parallelism = settings
        .pipeline
        .parallelism
        .unwrap_or_else(|| usize::from(available_parallelism().unwrap()) / 2);
    let stream = settings.hit_stream()?;
    let counters = Counters::register("tracker", &stream).context("registering reader counters")?;
    let mut tracker = Tracker::new(modules, parallelism, registrar, counters.clone());
    let config = ReaderConfig {
        stream,
        max_batch: MAX_BATCH,
        batch_time: BATCH_TIME,
    };

    let mut tasks = Tasks::default();
    let metrics_token = token.clone();
    tasks.spawn("metrics", async move {
        if let Err(e) = metrics_server::serve(port, metrics_token).await {
            tracing::error!("Metrics server failed: {e:#}");
        }
    });
    let read_token = token.clone();
    tasks.spawn("read", async move {
        shortas_stream::run(&config, &mut tracker, &counters, &read_token).await;
    });

    let result = tasks.supervise(&token).await;
    if let Err(e) = &result {
        tracing::error!("Click tracking stopped: {e:#}");
    }
    result
}
