use anyhow::Result;
use mongodb::Client;
use salvo::prelude::*;
use shortas_common::shutdown::finish_within;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::adapters;
use crate::adapters::api::app_state::AppState;
use crate::adapters::aws::dynamo::route_store::DynamoRouteStore;
use crate::adapters::mongodb::MongodbRouteStore;
use crate::adapters::rabbitmq::{RabbitMqPublisher, ResultPublisher};
use crate::adapters::safe_browsing::SafeBrowsingClient;
use crate::core::RouteStore;
use crate::settings::Settings;
use crate::worker::VerificationWorker;

async fn load_aws_config(settings: &crate::adapters::aws::settings::AwsSettings) -> aws_config::SdkConfig {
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

#[derive(Clone)]
pub struct AppBuilder {
    pub(super) settings: Settings,
    pub(super) route_store: Option<Box<dyn RouteStore + Send + Sync + 'static>>,
    pub(super) rabbitmq_publisher: Option<RabbitMqPublisher>,
    pub(super) safe_browsing_client: Option<SafeBrowsingClient>,
}

pub struct Api {
    pub settings: Settings,
    pub app_state: AppState,
}

impl Api {
    fn new(
        settings: Settings,
        route_store: Box<dyn RouteStore + Send + Sync>,
        rabbitmq_publisher: Option<RabbitMqPublisher>,
        safe_browsing_client: SafeBrowsingClient,
    ) -> Self {
        Api {
            app_state: AppState::new(
                route_store,
                rabbitmq_publisher.map(|p| Arc::new(p) as Arc<dyn ResultPublisher>),
                safe_browsing_client,
            ),
            settings,
        }
    }

    async fn start_server(self, stop: CancellationToken) -> Result<()> {
        let port = self.settings.server.port;
        info!("Starting server on port {}", port);

        let router = adapters::api::api_routes::routes();

        let app_state = self.app_state.clone();
        let app_state_arc = Arc::new(app_state.clone());

        // Create a handler to inject app_state
        struct AppStateInjector {
            state: Arc<AppState>,
        }

        #[async_trait]
        impl Handler for AppStateInjector {
            async fn handle(
                &self,
                _req: &mut Request,
                depot: &mut Depot,
                _res: &mut Response,
                ctrl: &mut FlowCtrl,
            ) {
                depot.insert_typed(self.state.clone());
                ctrl.call_next(_req, depot, _res).await;
            }
        }

        let doc = OpenApi::new("Route Verifier API", "0.1.0")
            .merge_router(&router)
            .info(
                salvo::oapi::Info::new("Route Verifier API", "0.1.0")
                    .description("Route safety verification service using Google Safe Browsing")
                    .contact(salvo::oapi::Contact::new().name("API Support").email("support@example.com"))
                    .license(salvo::oapi::License::new("MIT")),
            );

        let router = router
            .hoop(AppStateInjector { state: app_state_arc.clone() })
            .unshift(doc.into_router("/api-doc/openapi.json"))
            .unshift(SwaggerUi::new("/api-doc/openapi.json").into_router("/swagger-ui"));

        // Start verification worker in background
        let worker = VerificationWorker::new(app_state_arc.clone(), self.settings.worker.clone());
        let worker = tokio::spawn(worker.run(stop.clone()));

        let bind_address = format!("0.0.0.0:{}", port);
        info!("Binding to {}", bind_address);
        let acceptor = TcpListener::new(bind_address).bind().await;

        shortas_common::server::serve(acceptor, router, "public/ready", &stop, &self.settings.shutdown).await;
        // The check it is working on.
        let _ = finish_within(self.settings.shutdown.finish(), &stop, worker).await;

        Ok(())
    }

    pub async fn run(self, stop: CancellationToken) -> Result<()> {
        self.start_server(stop).await
    }
}

impl AppBuilder {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            route_store: None,
            rabbitmq_publisher: None,
            safe_browsing_client: None,
        }
    }

    pub async fn with_mongodb(&mut self) -> &mut Self {
        let mongodb = self.settings.mongodb.as_ref().expect("missing [mongodb] settings");
        match Client::with_uri_str(&mongodb.connection_string).await {
            Ok(client) => {
                let database = client.database(&mongodb.database_name);
                let store = MongodbRouteStore::new(&database, &mongodb.collection);
                self.route_store = Some(Box::new(store));
                info!("MongoDB connected successfully");
            }
            Err(e) => {
                warn!("Failed to connect to MongoDB: {}", e);
            }
        }
        self
    }

    pub async fn with_aws(&mut self) -> &mut Self {
        let dynamo_settings = self
            .settings
            .aws
            .dynamo
            .clone()
            .expect("aws.dynamo settings are required when APP_RUN_MODE starts with 'aws'");

        let config = load_aws_config(&self.settings.aws).await;
        let store = DynamoRouteStore::new(&config, dynamo_settings.routes_table);
        self.route_store = Some(Box::new(store));
        info!("DynamoDB route store initialized");

        self
    }

    pub async fn with_rabbitmq(&mut self) -> &mut Self {
        if let Some(ref rmq_settings) = self.settings.rabbitmq {
            match RabbitMqPublisher::new(rmq_settings).await {
                Ok(publisher) => {
                    self.rabbitmq_publisher = Some(publisher);
                }
                Err(e) => {
                    warn!("Failed to connect to RabbitMQ, continuing without publisher: {}", e);
                }
            }
        } else {
            info!("RabbitMQ settings not configured, skipping publisher");
        }
        self
    }

    pub fn with_safe_browsing_client(&mut self) -> &mut Self {
        let client = SafeBrowsingClient::new(&self.settings.safe_browsing);
        self.safe_browsing_client = Some(client);
        info!("Safe Browsing client initialized");
        self
    }

    pub fn build(&self) -> Result<Api> {
        info!("Building route-verifier application");

        let route_store = self
            .route_store
            .clone()
            .expect("Route store not initialized");

        let safe_browsing_client = self
            .safe_browsing_client
            .clone()
            .expect("Safe Browsing client not initialized");

        let api = Api::new(
            self.settings.clone(),
            route_store,
            self.rabbitmq_publisher.clone(),
            safe_browsing_client,
        );

        Ok(api)
    }
}
