//! Click Router - High-Performance URL Routing and Analytics Service
//!
//! This is the main entry point for the Click Router application, a high-performance
//! HTTP service that handles URL routing, redirects, and analytics collection.
//!
//! ## Features
//! - High-performance request routing with caching
//! - Real-time analytics and metrics collection
//! - Geographic and user agent detection
//! - Flexible module system for custom processing logic
//! - Prometheus metrics integration
//! - TLS/SSL support with dynamic certificate resolution
//!
//! ## Architecture
//! The application uses a flow-based processing model where requests pass through
//! multiple stages (Start, UrlExtract, Register, BuildResult, End), with each stage
//! handled by configurable modules.

use clap::Parser;
use http::StatusCode;
use mimalloc::MiMalloc;

/// mimalloc is faster than the system allocator for the small, frequent
/// allocations this service does on every request (route lookups, header
/// parsing, string formatting, etc.).
#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

use axum::{
    extract::{ConnectInfo, Request},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use tower_cookies::CookieManagerLayer;
use tower_http::trace::TraceLayer;
use tokio::time::{timeout, Duration};

use click_router::{
    adapters::{
        axum::{page_client::PageClient, parse_queries, AxumRequest, AxumResponse},
        proxy_protocol::ProxyProtocol,
        tls::SniAcceptor,
        RequestType, ResponseType,
    },
    app::AppBuilder,
    core::{
        flow_router::{FlowRouterResult, RedirectType},
        metrics::{Timer, METRICS},
        hits_register::HitRegistrar,
        metrics_endpoint::create_metrics_router,
    },
    get_flow_router, init_flow_router, server,
    settings::Settings,
};
use lazy_static::lazy_static;
use shortas_common::shutdown;

lazy_static! {
    /// Shared client for the `pages` service (not-found, blocked and index
    /// pages). Reused across requests so connections get pooled.
    static ref PAGE_CLIENT: PageClient = PageClient::default();
}

/// How long apps and caches may keep a link preview page, so preview edits
/// reach crawlers within minutes.
const HTML_CACHE_CONTROL: &str = "public, max-age=300";

/// An HTML page, such as a link preview. It is only for the client that asked,
/// so search engines are told not to index it.
fn html_response(content: String, status: StatusCode) -> Response {
    (
        status,
        [
            (http::header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (http::header::CACHE_CONTROL, HTML_CACHE_CONTROL),
            (http::header::HeaderName::from_static("x-robots-tag"), "noindex"),
        ],
        content,
    )
        .into_response()
}

/// Command-line arguments for the Click Router application
///
/// This structure defines all the configurable parameters that can be passed
/// via command line arguments or environment variables.
#[derive(Parser, Debug)]
#[command(version)]
pub struct Args {
    /// Application run mode (development, production, test)
    #[arg(short, long, default_value_t = String::from("production"), env("APP_RUN_MODE"))]
    pub run_mode: String,
    /// Path to the configuration directory
    #[arg(short, long, default_value_t = String::from("./config"), env("APP_CONFIG_PATH"))]
    pub config_path: String,
    /// Address and port for the main HTTP server
    #[arg(long, default_value_t = String::from("0.0.0.0:5800"), env("APP_LISTEN_ADDR"))]
    pub listen_addr: String,
    /// Address and port for the metrics HTTP server
    #[arg(long, default_value_t = String::from("0.0.0.0:9090"), env("APP_METRICS_ADDR"))]
    pub metrics_addr: String,
    /// Whether to enable metrics collection and endpoints
    #[arg(long, default_value_t = true, env("APP_ENABLE_METRICS"))]
    pub enable_metrics: bool,
}

/// Main HTTP request handler for the Click Router
///
/// This handler processes all incoming HTTP requests through the flow router,
/// collecting metrics and generating appropriate responses.
async fn redirect_handler(
    ConnectInfo(addr): ConnectInfo<std::net::SocketAddr>,
    req: Request,
) -> impl IntoResponse {
    // Start timing the request
    let request_timer = Timer::new();
    METRICS.requests_total.inc();
    METRICS.active_requests.inc();

    let router = get_flow_router();

    // Extract request components
    let (parts, _body) = req.into_parts();
    let uri = parts.uri.clone();
    let headers = parts.headers.clone();
    let method = parts.method.clone();
    let scheme = uri.scheme().cloned().unwrap_or(http::uri::Scheme::HTTP);

    // Build AxumRequest wrapper
    // Note: Cookies are handled by tower-cookies layer, so we create an empty jar here
    let cookie_jar = cookie::CookieJar::new();
    let axum_req = AxumRequest::from_parts(
        uri,
        headers,
        method,
        scheme,
        indexmap::IndexMap::new(), // TODO: Extract path params if needed
        parse_queries(parts.uri.query()),
        Some(addr),
        cookie_jar.clone(),
    );

    // Build AxumResponse wrapper
    let mut axum_res = AxumResponse::new(cookie_jar);

    // Wrap the entire request handling with a 5-second timeout
    let timeout_result = timeout(
        Duration::from_secs(5),
        router.handle(
            &RequestType::Axum(&axum_req),
            &ResponseType::Axum(&mut axum_res),
        ),
    )
    .await;

    let result = match timeout_result {
        Ok(result) => result,
        Err(_) => {
            // Timeout occurred
            tracing::warn!("Request timeout after 5 seconds");
            METRICS.requests_error.inc();
            request_timer.observe_duration_seconds(&METRICS.request_duration);
            METRICS.active_requests.dec();
            return (StatusCode::GATEWAY_TIMEOUT, "").into_response();
        }
    };

    // Handle the result and update metrics
    let response = match result {
        Ok(flow_result) => {
            METRICS.requests_success.inc();

            match flow_result {
                FlowRouterResult::Empty(status_code) => (status_code, "").into_response(),
                FlowRouterResult::Json(content, status_code) => {
                    (status_code, Json(content)).into_response()
                }
                FlowRouterResult::PlainText(content, status_code) => {
                    (status_code, content).into_response()
                }
                FlowRouterResult::Html(content, status_code) => html_response(content, status_code),
                FlowRouterResult::Image(data, content_type, status_code) => {
                    (
                        status_code,
                        [(http::header::CONTENT_TYPE, content_type)],
                        data,
                    )
                        .into_response()
                }
                FlowRouterResult::Proxied(url, status_code) => match PAGE_CLIENT.get(&url).await {
                    Ok(mut response) => {
                        // `pages` answers 200, also for the not-found page
                        *response.status_mut() = status_code;
                        response
                    }
                    Err(err) => {
                        tracing::error!(error = %err, url = %url, "failed to proxy request");
                        METRICS.requests_error.inc();
                        (StatusCode::BAD_GATEWAY, "").into_response()
                    }
                },
                FlowRouterResult::Redirect(url, redirect_type) => {
                    let status = match redirect_type {
                        RedirectType::Permanent => StatusCode::PERMANENT_REDIRECT,
                        RedirectType::Temporary => StatusCode::TEMPORARY_REDIRECT,
                    };
                    // Bytes, because a destination may be UTF-8
                    match http::HeaderValue::from_bytes(url.as_bytes()) {
                        Ok(location) => {
                            (status, [(http::header::LOCATION, location)], "").into_response()
                        }
                        Err(_) => {
                            METRICS.requests_error.inc();
                            (StatusCode::INTERNAL_SERVER_ERROR, "").into_response()
                        }
                    }
                }
                FlowRouterResult::Retargeting(url, _script_urls) => url.to_string().into_response(),
                FlowRouterResult::Error => {
                    METRICS.requests_error.inc();
                    (StatusCode::INTERNAL_SERVER_ERROR, "").into_response()
                }
            }
        }
        Err(_) => {
            METRICS.requests_error.inc();
            (StatusCode::INTERNAL_SERVER_ERROR, "").into_response()
        }
    };

    // Record request duration and decrement active requests
    request_timer.observe_duration_seconds(&METRICS.request_duration);
    METRICS.active_requests.dec();

    response
}

/// Main entry point for the Click Router application
///
/// This function initializes the application, sets up the flow router with all
/// necessary components, and starts both the main HTTP server and the metrics
/// server (if enabled).
///
/// The application supports:
/// - TLS/SSL termination with dynamic certificate resolution
/// - Concurrent main and metrics servers
/// - Configurable modules and adapters
/// - Comprehensive logging and monitoring
#[tokio::main]
async fn main() {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

    eprintln!("click-router: starting...");

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    eprintln!("click-router: rustls initialized");

    // Initialize tracing with Loki integration
    let loki_url = std::env::var("LOKI_URL").unwrap_or_else(|_| "http://loki:3100".to_string());

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));

    let loki_result = url::Url::parse(&loki_url).ok().and_then(|url| {
        tracing_loki::builder()
            .label("service", "click-router")
            .ok()
            .and_then(|b| b.build_url(url).ok())
    });

    match loki_result {
        Some((loki_layer, loki_task)) => {
            tracing_subscriber::registry()
                .with(filter)
                .with(tracing_subscriber::fmt::layer())
                .with(loki_layer)
                .init();
            tokio::spawn(loki_task);
        }
        None => {
            tracing_subscriber::registry()
                .with(filter)
                .with(tracing_subscriber::fmt::layer())
                .init();
            eprintln!("click-router: Failed to initialize Loki logging");
        }
    }

    eprintln!("click-router: tracing initialized");

    let stop = shutdown::on_signal().expect("Failed to listen for signals");

    dotenv::from_filename("./.env").ok();

    let args = Args::parse();

    eprintln!("click-router: args parsed");

    let settings = Settings::new(
        Some(args.run_mode.as_str()),
        Some(args.config_path.as_str()),
    )
    .unwrap();

    let tls_settings = settings.tls.clone();
    let shutdown_settings = settings.shutdown.clone();
    let proxy_protocol =
        ProxyProtocol::new(&settings.network, &settings.tls).expect("Invalid network settings");

    let app_builder = AppBuilder::new(settings)
        .with_trusted_proxies()
        .expect("Invalid network.trusted_proxies")
        .with_geo_ip()
        .with_ua_parser()
        .with_event_stream()
        .await;

    // On AWS, services use DynamoDB; everything else (local dev,
    // docker-compose "production") uses MongoDB. See AppBuilder::with_dynamo/
    // with_mongodb - both populate the same cache fields, so exactly one must run.
    let app_builder = if shortas_common::aws::is_aws(&args.run_mode) {
        app_builder.with_dynamo().await
    } else {
        app_builder.with_mongodb().await
    };

    let app_builder = app_builder.with_rabbitmq().with_default_modules();

    // Get crypto cache for dynamic certificate resolution before building
    let crypto_cache = app_builder.get_crypto_cache();

    let conversion_endpoints = app_builder
        .conversion_endpoints()
        .await
        .expect("Invalid conversion settings");

    let flow_router = app_builder.build();
    init_flow_router(flow_router);

    // Create routers for HTTP and HTTPS servers
    let app = Router::new()
        .merge(conversion_endpoints)
        // Axum's "/{*rest_path}" wildcard requires at least one segment after
        // the slash to capture, so it never matches the bare root path "/" -
        // every domain's index page has been 404ing at this routing layer,
        // before the request ever reaches RootModule. redirect_handler reads
        // the path straight off the request itself rather than a route
        // parameter, so it's safe to register for both patterns unchanged.
        .route("/", get(redirect_handler))
        .route("/{*rest_path}", get(redirect_handler))
        .layer(CookieManagerLayer::new())
        .layer(TraceLayer::new_for_http());

    tracing::info!("🚀 Starting Click Router");
    tracing::info!("   HTTP server: http://0.0.0.0:5800");
    tracing::info!("   HTTPS server: https://0.0.0.0:4433");

    // Start metrics server if enabled
    if args.enable_metrics {
        let metrics_router = create_metrics_router(stop.clone());

        tracing::info!("📊 Metrics endpoints enabled:");
        tracing::info!("   Metrics server: http://{}", args.metrics_addr);
        tracing::info!(
            "   • GET {}/health        - Health check",
            args.metrics_addr
        );
        tracing::info!(
            "   • GET {}/ready         - Readiness check",
            args.metrics_addr
        );
        tracing::info!(
            "   • GET {}/metrics       - Prometheus metrics",
            args.metrics_addr
        );
        tracing::info!(
            "   • GET {}/metrics/info  - Detailed metrics info",
            args.metrics_addr
        );

        // Start metrics server in background
        let metrics_addr = args.metrics_addr.clone();
        tokio::spawn(async move {
            let listener = tokio::net::TcpListener::bind(&metrics_addr)
                .await
                .expect("Failed to bind metrics server");
            tracing::info!("📊 Metrics server listening on http://{}", metrics_addr);
            axum::serve(listener, metrics_router)
                .await
                .expect("Metrics server failed");
        });
    } else {
        tracing::info!("📊 Metrics endpoints disabled (use --enable-metrics to enable)");
    }

    // Start main application server
    if proxy_protocol.is_some() {
        tracing::info!("Trusted proxies must send a PROXY protocol header");
    }
    if tls_settings.sni_enabled && crypto_cache.is_some() {
        tracing::info!("🔐 Certificates are selected by server name");
    } else {
        tracing::warn!("⚠️ Every HTTPS connection gets the fallback certificate");
    }

    let acceptor =
        SniAcceptor::new(&tls_settings, crypto_cache).expect("Failed to set up the TLS certificate");
    let http = tokio::net::TcpListener::bind("0.0.0.0:5800")
        .await
        .expect("Failed to bind HTTP server");
    let https = tokio::net::TcpListener::bind("0.0.0.0:4433")
        .await
        .expect("Failed to bind HTTPS server");

    tracing::info!("✅ Click Router started successfully!");
    tracing::info!("   HTTP:  http://0.0.0.0:5800");
    tracing::info!("   HTTPS: https://0.0.0.0:4433");
    tracing::info!("");

    server::serve(http, https, acceptor, proxy_protocol, app, &stop, &shutdown_settings)
        .await
        .expect("HTTP or HTTPS server failed");

    // The clicks of the requests that were answered last.
    let limit = shutdown_settings.finish();
    let lost = get_flow_router().hit_registrar().finish(limit).await;
    if lost > 0 {
        tracing::error!(clicks = lost, "Stopped before all clicks were published");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn html_results_are_short_lived_unindexed_pages() {
        let response = html_response("<!doctype html><title>Sale</title>".to_string(), StatusCode::OK);
        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers();
        assert_eq!(headers[http::header::CONTENT_TYPE], "text/html; charset=utf-8");
        assert_eq!(headers[http::header::CACHE_CONTROL], "public, max-age=300");
        assert_eq!(headers["x-robots-tag"], "noindex");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(&body[..], b"<!doctype html><title>Sale</title>");
    }
}
