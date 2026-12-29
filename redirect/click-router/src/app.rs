use aws_config::timeout::TimeoutConfig;
use aws_config::SdkConfig;
use std::time::Duration;
use tracing::info;

use std::sync::Arc;

use shortas_stream::Provider;

use crate::{
    adapters::{
        api::conversion_endpoints::{not_found_prefix, ConversionEndpoints},
        aws::{
            dynamo::{
                conversion_store::DynamoConversionStore, crypto_store::DynamoCryptoStore, routes_store::DynamoRoutesStore,
                user_settings_store::DynamoUserSettingsStore,
            },
            settings::AWS,
        },
        event_stream::{StreamConversionPublisher, StreamHitRegistrar},
        fluvio::{conversion_publisher::FluvioConversionPublisher, hit_registrar::FluvioHitRegistrar},
        geo_ip::geo_ip_location_detector::GeoIPLocationDetector,
        moka::{
            conversion_cache::MokaConversionCache,
            crypto_cache::MokaCryptoCache,
            qr_code_cache::MokaQrCodeCache, routes_cache::MokaRoutesCache, settings::Moka,
            user_settings_cache::MokaUserSettingsCache,
        },
        mongodb::{
            conversion_store::MongodbConversionStore, crypto_store::MongodbCryptoStore,
            routes_store::MongodbRoutesStore, settings::Mongodb,
            user_settings_store::MongodbUserSettingsStore,
        },
        rabbitmq::consumer::start_cache_invalidation_consumer,
        uaparser::user_agent_detector::UAParserUserAgentDetector,
        CryptoCacheType, CryptoStoreType, HitRegistrarType,
        LocationDetectorType, RoutesCacheType, RoutesStoreType, UserAgentDetectorType,
        UserSettingsCacheType, UserSettingsStoreType,
    },
    core::{
        client_address::TrustedProxies,
        conversion_publisher::ConversionPublisher,
        flow_router::FlowRouter,
        modules::{
            acme_challenge::AcmeChallengeModule, blocked::BlockedModule,
            conditional::ConditionalModule, not_found::NotFoundModule, qr_code::QrCodeModule,
            open_graph::OpenGraphModule, redirect_only::RedirectOnlyModule, root::RootModule, FlowModules,
        },
    },
    settings::Settings,
};

#[derive(Default)]
pub struct AppBuilder {
    settings: Settings,
    modules: Vec<FlowModules>,
    user_settings_cache: Option<UserSettingsCacheType>,
    routes_cache: Option<RoutesCacheType>,
    crypto_cache: Option<CryptoCacheType>,
    conversion_cache: Option<MokaConversionCache>,
    qr_code_cache: Option<Arc<MokaQrCodeCache>>,
    user_agent_detector: Option<UserAgentDetectorType>,
    location_detector: Option<LocationDetectorType>,
    hit_registrar: Option<HitRegistrarType>,
    /// Believed for clicks and conversions alike.
    trusted_proxies: TrustedProxies,
}

impl AppBuilder {
    async fn load_aws_config(&self, settings: AWS) -> SdkConfig {
        let mut shared_config = aws_config::defaults(aws_config::BehaviorVersion::latest());

        // Configure timeouts for optimal performance
        let timeout_config = TimeoutConfig::builder()
            .connect_timeout(Duration::from_secs(5)) // Connection establishment timeout
            .read_timeout(Duration::from_secs(5)) // Socket read timeout
            .operation_timeout(Duration::from_secs(10)) // Overall operation timeout
            .operation_attempt_timeout(Duration::from_secs(5)) // Single attempt timeout
            .build();

        shared_config = shared_config.timeout_config(timeout_config);

        if settings.local {
            let endpoint = settings
                .localstack_endpoint
                .unwrap_or("http://localhost:4566".to_string());

            info!("  {} -> {}", "localstack", endpoint);
            shared_config = shared_config.endpoint_url(endpoint);
        }

        shared_config.load().await
    }

    async fn init_dynamo_stores(
        &self,
        settings: &AWS,
    ) -> (
        DynamoRoutesStore,
        DynamoCryptoStore,
        DynamoUserSettingsStore,
    ) {
        let aws_config = &self.load_aws_config(settings.clone()).await;

        let routes_store =
            DynamoRoutesStore::new(&aws_config, settings.dynamo.routes_table.clone());

        let crypto_store =
            DynamoCryptoStore::new(&aws_config, settings.dynamo.encryption_table.clone());

        let user_settings_store =
            DynamoUserSettingsStore::new(&aws_config, settings.dynamo.user_settings_table.clone());

        (routes_store, crypto_store, user_settings_store)
    }

    async fn init_moka_cache_with_dynamo_stores(
        &self,
        moka_settings: &Moka,
        aws_settings: &AWS,
    ) -> (
        RoutesCacheType,
        CryptoCacheType,
        UserSettingsCacheType,
        Arc<MokaQrCodeCache>,
    ) {
        let (routes_store, crypto_store, user_settings_store) =
            self.init_dynamo_stores(&aws_settings).await;

        let routes_cache = RoutesCacheType::Moka(MokaRoutesCache::new(
            RoutesStoreType::Dynamo(routes_store),
            moka_settings.routes_cache.clone(),
        ));

        let crypto_cache = CryptoCacheType::Moka(MokaCryptoCache::new(
            CryptoStoreType::Dynamo(crypto_store),
            moka_settings.crypto_cache.clone(),
        ));

        let user_settings_cache = UserSettingsCacheType::Moka(MokaUserSettingsCache::new(
            UserSettingsStoreType::Dynamo(user_settings_store),
            moka_settings.user_settings_cache.clone(),
        ));

        let qr_code_cache = Arc::new(MokaQrCodeCache::new(moka_settings.qr_code_cache.clone()));

        (
            routes_cache,
            crypto_cache,
            user_settings_cache,
            qr_code_cache,
        )
    }

    pub async fn with_dynamo(mut self) -> Self {
        let (routes_cache, crypto_cache, user_settings_cache, qr_code_cache) = self
            .init_moka_cache_with_dynamo_stores(&self.settings.moka, &self.settings.aws)
            .await;

        let aws_config = self.load_aws_config(self.settings.aws.clone()).await;
        self.conversion_cache = Some(MokaConversionCache::new(
            Arc::new(DynamoConversionStore::new(
                &aws_config,
                self.settings.aws.dynamo.conversions_table.clone(),
            )),
            &self.settings.moka.conversion_cache,
        ));
        self.crypto_cache = Some(crypto_cache);
        self.routes_cache = Some(routes_cache);
        self.user_settings_cache = Some(user_settings_cache);
        self.qr_code_cache = Some(qr_code_cache);
        self
    }

    async fn init_mongodb_stores(
        &self,
        settings: &Mongodb,
    ) -> (
        MongodbRoutesStore,
        MongodbCryptoStore,
        MongodbUserSettingsStore,
    ) {
        let routes_store = MongodbRoutesStore::new(&settings).await;

        let crypto_store = MongodbCryptoStore::new(&settings).await;

        let user_settings_store = MongodbUserSettingsStore::new(&settings).await;

        (routes_store, crypto_store, user_settings_store)
    }

    async fn init_moka_cache_with_mongodb_stores(
        &self,
        moka_settings: &Moka,
        mongodb_settings: &Mongodb,
    ) -> (
        RoutesCacheType,
        CryptoCacheType,
        UserSettingsCacheType,
        Arc<MokaQrCodeCache>,
    ) {
        let (routes_store, crypto_store, user_settings_store) =
            self.init_mongodb_stores(&mongodb_settings).await;

        let routes_cache = RoutesCacheType::Moka(MokaRoutesCache::new(
            RoutesStoreType::Mongodb(routes_store),
            moka_settings.routes_cache.clone(),
        ));

        let crypto_cache = CryptoCacheType::Moka(MokaCryptoCache::new(
            CryptoStoreType::Mongodb(crypto_store),
            moka_settings.crypto_cache.clone(),
        ));

        let user_settings_cache = UserSettingsCacheType::Moka(MokaUserSettingsCache::new(
            UserSettingsStoreType::Mongodb(user_settings_store),
            moka_settings.user_settings_cache.clone(),
        ));

        let qr_code_cache = Arc::new(MokaQrCodeCache::new(moka_settings.qr_code_cache.clone()));

        (
            routes_cache,
            crypto_cache,
            user_settings_cache,
            qr_code_cache,
        )
    }

    pub async fn with_mongodb(mut self) -> Self {
        let mongodb = self.settings.mongodb.as_ref().expect("Missing [mongodb] settings");
        let (routes_cache, crypto_cache, user_settings_cache, qr_code_cache) = self
            .init_moka_cache_with_mongodb_stores(&self.settings.moka, mongodb)
            .await;

        self.conversion_cache = Some(MokaConversionCache::new(
            Arc::new(MongodbConversionStore::new(mongodb).await),
            &self.settings.moka.conversion_cache,
        ));
        self.crypto_cache = Some(crypto_cache);
        self.routes_cache = Some(routes_cache);
        self.user_settings_cache = Some(user_settings_cache);
        self.qr_code_cache = Some(qr_code_cache);

        self
    }

    pub fn with_rabbitmq(self) -> Self {
        if let Some(ref rmq_settings) = self.settings.rabbitmq {
            if let (Some(ref routes_cache), Some(ref user_settings_cache)) =
                (&self.routes_cache, &self.user_settings_cache)
            {
                start_cache_invalidation_consumer(
                    rmq_settings.clone(),
                    routes_cache.clone(),
                    user_settings_cache.clone(),
                    self.crypto_cache.clone(),
                    self.conversion_cache.clone(),
                );
            } else {
                tracing::warn!(
                    "RabbitMQ consumer requires caches to be initialized first, skipping"
                );
            }
        } else {
            tracing::info!("RabbitMQ settings not configured, skipping consumer");
        }
        self
    }

    /// Sends clicks to the event stream of the environment.
    pub async fn with_event_stream(mut self) -> Self {
        let stream = &self.settings.event_stream;
        let hit_registrar = if stream.provider == Provider::Fluvio {
            let fluvio = self.settings.fluvio.as_ref().expect("Missing [fluvio] settings");
            HitRegistrarType::Fluvio(FluvioHitRegistrar::new(&fluvio.hit_stream))
        } else {
            let registrar = StreamHitRegistrar::new(stream).await;
            HitRegistrarType::Stream(registrar.unwrap_or_else(|error| panic!("{error:#}")))
        };

        self.hit_registrar = Some(hit_registrar);

        self
    }
    pub fn with_none_hit_registrar(mut self) -> Self {
        let hit_registrar = HitRegistrarType::None();

        self.hit_registrar = Some(hit_registrar);

        self
    }

    pub fn with_geo_ip(mut self) -> Self {
        let detector = GeoIPLocationDetector::new(&self.settings.geo_ip)
            .unwrap_or_else(|error| panic!("{error:#}"));
        let location_detector = LocationDetectorType::GeoIP(detector);

        self.location_detector = Some(location_detector);

        self
    }

    pub fn with_none_location_detector(mut self) -> Self {
        let location_detector = LocationDetectorType::None();

        self.location_detector = Some(location_detector);

        self
    }

    pub fn with_ua_parser(mut self) -> Self {
        let user_agent_detector = UserAgentDetectorType::UAParser(UAParserUserAgentDetector::new(
            &self.settings.uaparser,
        ));

        self.user_agent_detector = Some(user_agent_detector);

        self
    }

    pub fn with_none_user_agent_detector(mut self) -> Self {
        let user_agent_detector = UserAgentDetectorType::None();

        self.user_agent_detector = Some(user_agent_detector);

        self
    }

    pub fn with_default_modules(mut self) -> Self {
        // ACME challenge module must be first to handle /.well-known/acme-challenge/ requests
        // Uses routes_cache since challenges are stored as routes with ChallengeRouting policy
        if let Some(routes_cache) = &self.routes_cache {
            self.modules.push(FlowModules::AcmeChallenge(
                AcmeChallengeModule::new(routes_cache.clone()),
            ));
        } else {
            tracing::warn!(
                "Routes cache not initialized, ACME challenge module will not be available"
            );
        }

        self.modules.push(FlowModules::Root(RootModule::new(
            self.settings.redirect.clone(),
        )));

        // Blocked module - prevents redirection for blocked routes
        self.modules.push(FlowModules::Blocked(BlockedModule::new(
            self.settings.redirect.clone(),
        )));

        // Initialize QR code module with cache and optional QR images base URL
        if let Some(qr_cache) = &self.qr_code_cache {
            self.modules
                .push(FlowModules::QrCode(QrCodeModule::with_defaults(
                    qr_cache.clone(),
                    self.settings.redirect.qr_images_base_url.clone(),
                )));
        } else {
            tracing::warn!("QR code cache not initialized, QR code module will not be available");
        }

        self.modules
            .push(FlowModules::Conditional(ConditionalModule::new()));

        self.modules.push(FlowModules::NotFound(NotFoundModule::new(
            self.settings.redirect.clone(),
        )));

        // Link previews for crawlers. After Blocked and NotFound, so routes that
        // don't redirect never get one; before RedirectOnly, so a preview fetch
        // skips registration itself.
        self.modules
            .push(FlowModules::OpenGraph(OpenGraphModule::new()));

        self.modules
            .push(FlowModules::RedirectOnly(RedirectOnlyModule::new()));

        self
    }

    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            ..Default::default()
        }
    }

    /// Reads the proxies whose forwarded addresses are believed. Without
    /// this, none are.
    pub fn with_trusted_proxies(mut self) -> anyhow::Result<Self> {
        self.trusted_proxies = TrustedProxies::parse(&self.settings.network.trusted_proxies)?;
        Ok(self)
    }

    pub fn build(self) -> FlowRouter {
        FlowRouter::default(
            self.routes_cache.clone().unwrap(),
            self.user_settings_cache.clone().unwrap(),
            self.user_agent_detector.clone().unwrap(),
            self.location_detector.clone().unwrap(),
            self.hit_registrar.clone().unwrap(),
            self.modules.clone(),
        )
        .with_click_ids(self.settings.redirect.click_ids_enabled)
        .with_trusted_proxies(self.trusted_proxies.clone())
    }

    /// The conversion endpoints. When off, their path still answers not found.
    pub async fn conversion_endpoints(&self) -> anyhow::Result<axum::Router> {
        let settings = &self.settings.conversions;
        let stream = &self.settings.event_stream;
        let definitions = match &self.conversion_cache {
            Some(definitions) if settings.enabled => definitions.clone(),
            _ => return Ok(not_found_prefix()),
        };
        let publisher: Arc<dyn ConversionPublisher> = if stream.provider == Provider::Fluvio {
            Arc::new(FluvioConversionPublisher::new(&settings.stream))
        } else {
            Arc::new(StreamConversionPublisher::new(stream).await?)
        };
        Ok(ConversionEndpoints::new(settings, self.trusted_proxies.clone(), definitions, publisher)?.router())
    }

    /// Get the crypto cache for dynamic TLS certificate resolution
    pub fn get_crypto_cache(&self) -> Option<CryptoCacheType> {
        self.crypto_cache.clone()
    }
}
