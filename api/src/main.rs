//! Management API - Rust implementation of the URL shortening management service.
//! Build timestamp: 2026-05-12T16:40:00Z
//!
//! This service provides REST APIs for managing routes, domains, workspaces,
//! certificates, and analytics.

use anyhow::Result;
use clap::Parser;
use salvo::prelude::*;
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use tokio::task::JoinSet;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

use api::application::services::shared_domains::seed_shared_domains;
use api::infrastructure::messaging::{
    NotificationPublisher, OutboxProcessor, RabbitMqConsumer,
};
use api::presentation::controllers::api_routes;
use api::presentation::middleware::{AppState, AppStateMiddleware};
use api::settings::Settings;
use shortas_common::shutdown;

/// Command-line arguments for the Management API.
#[derive(Parser, Debug)]
#[command(version)]
pub struct Args {
    /// Application run mode (development, production, test)
    #[arg(short, long, default_value_t = String::from("development"), env("APP_RUN_MODE"))]
    pub run_mode: String,
    /// Path to the configuration directory
    #[arg(short, long, default_value_t = String::from("./config"), env("APP_CONFIG_PATH"))]
    pub config_path: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    shortas_common::install_crypto_provider();
    // Initialize logging
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .with_target(true)
        .with_thread_ids(true)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    info!("Starting Management API v{}", env!("CARGO_PKG_VERSION"));

    let stop = shutdown::on_signal()?;

    // Load .env file if present
    dotenv::from_filename("./.env").ok();

    // Parse command line arguments
    let args = Args::parse();
    info!("Run mode: {}, Config path: {}", args.run_mode, args.config_path);

    // Load settings
    let settings = Settings::new(Some(&args.run_mode), Some(&args.config_path))?;
    info!("Loaded configuration");

    // Create database pool
    let pool = PgPoolOptions::new()
        .max_connections(settings.database.max_connections)
        .connect(&settings.database.connection_string())
        .await?;
    info!("Connected to database");

    // Run migrations
    info!("Running database migrations...");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await?;
    info!("Database migrations completed");

    // Create application state
    let app_state = AppState::new(settings.clone(), pool.clone()).await?;
    info!("Initialized application state");

    seed_shared_domains(
        app_state.domain_repo.as_ref(),
        app_state.outbox_repo.as_ref(),
        &settings.shared_domains.names,
    )
    .await?;

    // Start background services, which end when `stop` is cancelled
    let mut background = JoinSet::new();
    let notification_publisher = Arc::new(NotificationPublisher::new(&settings.rabbitmq).await?);

    let outbox_processor = OutboxProcessor::new(
        pool.connect_options().as_ref().clone(),
        app_state.outbox_repo.clone(),
        app_state.search_service.clone(),
        app_state.route_repo.clone(),
        app_state.domain_repo.clone(),
        app_state.invitation_repo.clone(),
        notification_publisher,
        app_state.route_verifier.clone(),
        app_state.domain_verifier.clone(),
        app_state.conversion_repo.clone(),
        app_state.click_router.clone(),
        app_state.plan_enforcement.clone(),
        app_state.route_service.clone(),
    );

    let outbox_stop = stop.clone();
    background.spawn(async move { outbox_processor.start(&outbox_stop).await });
    info!("Started outbox processor");

    // Send conversion coverage to the router and finish activations
    let coverage_sync = app_state.coverage_sync.clone();
    let coverage_stop = stop.clone();
    background.spawn(async move { coverage_sync.run(&coverage_stop).await });

    // Start RabbitMQ consumers
    let consumer = Arc::new(RabbitMqConsumer::new(&settings.rabbitmq));

    let domain_consumer = consumer.clone();
    let domain_repo = app_state.domain_repo.clone();
    let domain_stop = stop.clone();
    background.spawn(async move { domain_consumer.run_domain_verification_consumer(domain_repo, &domain_stop).await });

    let certificate_consumer = consumer.clone();
    let certified_domains = app_state.domain_repo.clone();
    let certificate_stop = stop.clone();
    background.spawn(async move { certificate_consumer.run_certificate_consumer(certified_domains, &certificate_stop).await });

    let routes = app_state.route_safety_repo.clone();
    let status_stop = stop.clone();
    background.spawn(async move { consumer.run_route_status_consumer(routes, &status_stop).await });

    // Build router
    let api_router = api_routes(settings.jwt.clone(), settings.mcp.clone(), settings.billing.enabled());

    // Add OpenAPI documentation
    let doc = OpenApi::new("Management API", env!("CARGO_PKG_VERSION")).merge_router(&api_router);

    // Build final router with middleware
    let router = Router::new()
        .hoop(AppStateMiddleware::new(app_state))
        .push(api_router)
        .unshift(doc.into_router("/api-doc/openapi.json"))
        .unshift(SwaggerUi::new("/api-doc/openapi.json").into_router("/swagger-ui"));

    // Start server
    let bind_address = format!("{}:{}", settings.server.host, settings.server.port);
    info!("Starting server on {}", bind_address);

    let bind_address: &'static str = Box::leak(bind_address.into_boxed_str());
    let acceptor = TcpListener::new(bind_address).bind().await;

    shortas_common::server::serve(acceptor, router, "health/ready", &stop, &settings.shutdown).await;
    let _ = shutdown::finish_within(settings.shutdown.finish(), &stop, background.join_all()).await;

    info!("Server shutdown complete");
    Ok(())
}
