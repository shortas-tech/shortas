use anyhow::Result;
use chrono::{Duration, Utc};
use shortas_common::shutdown::CancellationToken;
use std::sync::Arc;
use tracing::{error, info, warn};

use crate::adapters::click_router_api::ClickRouterApiClient;
use crate::adapters::rabbitmq::{CertificateReport, ConsumerConfig, DomainStateChangedMessage, RabbitMqConsumer};
use crate::adapters::OrderStoreType;
use crate::core::{CertificateReporter, OrderStore};
use crate::model::CertificateOrder;
use crate::settings::Settings;

/// Worker that consumes domain verification events and creates certificate orders
/// for newly verified domains
pub struct DomainConsumer {
    settings: Settings,
    order_store: OrderStoreType,
    api_client: Arc<ClickRouterApiClient>,
    reporter: Arc<dyn CertificateReporter>,
}

impl DomainConsumer {
    pub fn new(
        settings: Settings,
        order_store: OrderStoreType,
        api_client: Arc<ClickRouterApiClient>,
        reporter: Arc<dyn CertificateReporter>,
    ) -> Self {
        Self {
            settings,
            order_store,
            api_client,
            reporter,
        }
    }

    pub async fn run(self, stop: CancellationToken) -> Result<()> {
        info!("Domain consumer starting...");

        let consumer = RabbitMqConsumer::new(
            self.settings.rabbitmq.clone(),
            ConsumerConfig {
                exchange: self.settings.rabbitmq.domain_exchange.clone(),
                routing_key: String::new(),
                consumer_tag: "cert-bot-domain-consumer".to_string(),
            },
        );

        let handler = DomainMessageHandler {
            settings: self.settings,
            order_store: self.order_store,
            api_client: self.api_client,
            reporter: self.reporter,
        };

        let handler = Arc::new(handler);

        consumer
            .run(&stop, move |data| {
                let handler = Arc::clone(&handler);
                async move { handler.handle_message(&data).await }
            })
            .await
    }
}

struct DomainMessageHandler {
    settings: Settings,
    order_store: OrderStoreType,
    api_client: Arc<ClickRouterApiClient>,
    reporter: Arc<dyn CertificateReporter>,
}

impl DomainMessageHandler {
    async fn handle_message(&self, data: &[u8]) -> Result<()> {
        let message: DomainStateChangedMessage = serde_json::from_slice(data)?;

        info!(
            "Received domain state change: {} -> {}",
            message.domain_name, message.status
        );

        // Only process verified domains
        if message.status != "verified" {
            return Ok(());
        }

        // Check if certificate already exists and is valid
        let needs_cert = match self
            .api_client
            .get_certificate(&message.domain_name)
            .await
        {
            Ok(Some(cert)) => {
                // Makes up for a lost report, and for a domain that was
                // removed and added again.
                if let Some(expires_at) = cert.expiry() {
                    let domain_name = message.domain_name.clone();
                    self.reporter.report(CertificateReport::Issued { domain_name, expires_at }).await;
                }
                // Check if certificate expires within renewal window
                cert.expiry().map_or(true, |exp| {
                    exp < Utc::now() + Duration::days(self.settings.renewal.renewal_days_before)
                })
            }
            Ok(None) => true,
            Err(e) => {
                warn!(
                    "Error checking certificate for {}: {}, will create order",
                    message.domain_name, e
                );
                true
            }
        };

        if !needs_cert {
            info!(
                "Certificate for {} is still valid, skipping",
                message.domain_name
            );
            return Ok(());
        }

        // Check if there's already an active order
        if let Ok(Some(_)) = self
            .order_store
            .get_active_order_for_domain(&message.domain_name)
            .await
        {
            info!(
                "Active order already exists for {}, skipping",
                message.domain_name
            );
            return Ok(());
        }

        // Create certificate order
        let order = CertificateOrder::new(
            message.domain_name.clone(),
            message.owner_id.clone(),
            self.settings.worker.max_retries,
        );

        match self.order_store.store_order(&order).await {
            Ok(_) => {
                info!(
                    "Created certificate order for newly verified domain: {}",
                    message.domain_name
                );
            }
            Err(e) => {
                error!(
                    "Failed to create certificate order for {}: {}",
                    message.domain_name, e
                );
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::memory::MemoryOrderStore;
    use crate::worker::test_reporter::Reports;
    use chrono::{DateTime, Utc};
    use serde_json::json;
    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const DOMAIN: &str = "go.example.com";

    /// What a check with `status` leads to when the router has a certificate
    /// that expires at `expires_at`: the number of orders and the reports.
    async fn after_check(status: &str, expires_at: Option<DateTime<Utc>>) -> (usize, Vec<CertificateReport>) {
        let router = MockServer::start().await;
        let answer = match expires_at {
            Some(at) => ResponseTemplate::new(200).set_body_json(json!({ "key": "", "cert": "", "expires_at": at })),
            None => ResponseTemplate::new(404),
        };
        Mock::given(path("/v1/certificates/go.example.com")).respond_with(answer).mount(&router).await;
        let config = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        let mut settings = Settings::new(Some("test"), Some(config)).unwrap();
        settings.click_router_api.base_url = router.uri();
        let (store, reports) = (Arc::new(MemoryOrderStore::default()), Arc::new(Reports::default()));
        let handler = DomainMessageHandler {
            api_client: Arc::new(ClickRouterApiClient::new(&settings.click_router_api).unwrap()),
            settings,
            order_store: OrderStoreType::Test(store.clone()),
            reporter: reports.clone(),
        };
        let message = json!({ "domain_name": DOMAIN, "owner_id": "u1", "status": status });
        handler.handle_message(&serde_json::to_vec(&message).unwrap()).await.unwrap();
        let orders = store.0.lock().unwrap().len();
        (orders, reports.taken())
    }

    #[tokio::test]
    async fn an_existing_certificate_is_reported_after_every_check() {
        shortas_common::install_crypto_provider();
        // Both ends without fractions of a second, as in a certificate.
        let in_days = |days| DateTime::from_timestamp((Utc::now() + Duration::days(days)).timestamp(), 0).unwrap();
        let issued = |expires_at| vec![CertificateReport::Issued { domain_name: DOMAIN.into(), expires_at }];
        let (fresh, due) = (in_days(60), in_days(20));
        assert_eq!(after_check("verified", Some(fresh)).await, (0, issued(fresh)));
        assert_eq!(after_check("verified", Some(due)).await, (1, issued(due)), "due for renewal");
        assert_eq!(after_check("verified", None).await, (1, vec![]));
        assert_eq!(after_check("failed", Some(fresh)).await, (0, vec![]));
    }
}
