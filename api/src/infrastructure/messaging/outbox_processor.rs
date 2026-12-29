//! Outbox processor for reliable message delivery.

use anyhow::Context;
use std::sync::Arc;
use std::time::Duration;
use shortas_common::shutdown::CancellationToken;
use tokio::time::interval;
use tracing::{error, info, warn};

use crate::application::services::{PlanEnforcementService, RouteService};
use crate::domain::entities::OutboxMessageType;
use crate::domain::traits::{ConversionRepository, DomainRepository, InvitationRepository, OutboxRepository, RouteRepository};
use crate::infrastructure::http_clients::{ClickRouterClient, DomainVerifierClient, RouteVerifierClient};
use crate::infrastructure::search::ElasticsearchService;

use super::NotificationPublisher;

/// Outbox processor background service.
pub struct OutboxProcessor {
    outbox_repo: Arc<dyn OutboxRepository>,
    search_service: Arc<ElasticsearchService>,
    route_repo: Arc<dyn RouteRepository>,
    domain_repo: Arc<dyn DomainRepository>,
    invitation_repo: Arc<dyn InvitationRepository>,
    notification_publisher: Arc<NotificationPublisher>,
    route_verifier_client: Arc<RouteVerifierClient>,
    domain_verifier_client: Arc<DomainVerifierClient>,
    conversion_repo: Arc<dyn ConversionRepository>,
    click_router: Arc<ClickRouterClient>,
    plan_enforcement: Arc<PlanEnforcementService>,
    route_service: Arc<RouteService>,
}

impl OutboxProcessor {
    /// Create a new outbox processor.
    pub fn new(
        outbox_repo: Arc<dyn OutboxRepository>,
        search_service: Arc<ElasticsearchService>,
        route_repo: Arc<dyn RouteRepository>,
        domain_repo: Arc<dyn DomainRepository>,
        invitation_repo: Arc<dyn InvitationRepository>,
        notification_publisher: Arc<NotificationPublisher>,
        route_verifier_client: Arc<RouteVerifierClient>,
        domain_verifier_client: Arc<DomainVerifierClient>,
        conversion_repo: Arc<dyn ConversionRepository>,
        click_router: Arc<ClickRouterClient>,
        plan_enforcement: Arc<PlanEnforcementService>,
        route_service: Arc<RouteService>,
    ) -> Self {
        Self {
            outbox_repo,
            search_service,
            route_repo,
            domain_repo,
            invitation_repo,
            notification_publisher,
            route_verifier_client,
            domain_verifier_client,
            conversion_repo,
            click_router,
            plan_enforcement,
            route_service,
        }
    }

    /// Start processing outbox messages.
    pub async fn start(&self, stop: &CancellationToken) {
        let mut process_interval = interval(Duration::from_secs(5));
        let mut cleanup_interval = interval(Duration::from_secs(3600)); // Hourly cleanup
        let mut invitation_expiry_interval = interval(Duration::from_secs(3600)); // Hourly

        info!("Started outbox processor");

        match self.outbox_repo.requeue_interrupted().await {
            Ok(0) => {}
            Ok(count) => info!("Requeued {} interrupted messages", count),
            Err(e) => error!("Failed to requeue interrupted messages: {}", e),
        }

        loop {
            tokio::select! {
                _ = stop.cancelled() => {
                    info!("Shutting down outbox processor");
                    break;
                }
                _ = process_interval.tick() => {
                    self.process_pending(stop).await;
                }
                _ = cleanup_interval.tick() => {
                    self.cleanup_old_messages().await;
                }
                _ = invitation_expiry_interval.tick() => {
                    self.expire_overdue_invitations().await;
                }
            }
        }
    }

    /// Process pending outbox messages.
    async fn process_pending(&self, stop: &CancellationToken) {
        // Fetch up to 100 pending messages
        let messages = match self.outbox_repo.get_pending(100).await {
            Ok(msgs) => msgs,
            Err(e) => {
                error!("Failed to fetch pending outbox messages: {}", e);
                return;
            }
        };

        if messages.is_empty() {
            return;
        }

        info!("Processing {} outbox messages", messages.len());

        for message in messages {
            if stop.is_cancelled() {
                return;
            }

            // Mark as processing
            if let Err(e) = self.outbox_repo.mark_processing(message.id).await {
                warn!("Failed to mark message {} as processing: {}", message.id, e);
                continue;
            }

            // Process based on message type
            let result = match message.message_type {
                OutboxMessageType::IndexRoute => {
                    self.process_index_route(&message.payload).await
                }
                OutboxMessageType::DeleteRouteIndex => {
                    self.process_delete_route_index(&message.payload).await
                }
                OutboxMessageType::VerifyDomain => {
                    self.process_verify_domain(&message.payload).await
                }
                OutboxMessageType::CheckRouteSafety => {
                    self.process_check_route_safety(&message.payload).await
                }
                OutboxMessageType::DeleteRouteSafetyCheck => {
                    self.process_delete_route_safety_check(&message.payload).await
                }
                OutboxMessageType::PublishNotificationEvent => {
                    self.notification_publisher.publish(&message.payload).await
                }
                OutboxMessageType::PropagateConversion => {
                    self.process_propagate_conversion(&message.payload).await
                }
                OutboxMessageType::RemoveDomainVerification => {
                    self.process_remove_domain_verification(&message.payload).await
                }
                OutboxMessageType::ReconcileEntitlements => {
                    self.process_reconcile_entitlements(&message.payload).await
                }
                OutboxMessageType::SyncDomainRoutes => {
                    self.process_sync_domain_routes(&message.payload).await
                }
                OutboxMessageType::SyncRoute => self.process_sync_route(&message.payload).await,
                OutboxMessageType::ReconcileOwnerBlock => {
                    self.process_reconcile_owner_block(&message.payload).await
                }
            };

            match result {
                Ok(()) => {
                    if let Err(e) = self.outbox_repo.mark_completed(message.id).await {
                        error!("Failed to mark message {} as completed: {}", message.id, e);
                    }
                }
                Err(e) => {
                    let error_msg = format!("{e:#}");
                    error!("Failed to process message {}: {}", message.id, error_msg);
                    if let Err(e) = self.outbox_repo.mark_failed(message.id, &error_msg).await {
                        error!("Failed to mark message {} as failed: {}", message.id, e);
                    }
                }
            }
        }
    }

    /// Process index route message.
    async fn process_index_route(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let route_id = payload["route_id"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Missing route_id"))?;

        let route_uuid = uuid::Uuid::parse_str(route_id)?;

        let route = self
            .route_repo
            .get_by_id(route_uuid)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Route not found: {}", route_id))?;

        self.search_service.index_route(&route).await.with_context(|| format!("indexing route {route_id} failed"))?;

        info!("Indexed route: {}", route_id);
        Ok(())
    }

    /// Process delete route index message.
    async fn process_delete_route_index(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let route_id = payload["route_id"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Missing route_id"))?;

        let route_uuid = uuid::Uuid::parse_str(route_id)?;

        self.search_service
            .delete_route(route_uuid)
            .await
            .with_context(|| format!("removing route {route_id} from the search index failed"))?;

        info!("Deleted route index: {}", route_id);
        Ok(())
    }

    /// Process check route safety message: register the route with
    /// route-verifier so its background worker keeps checking the
    /// destination against Safe Browsing.
    async fn process_check_route_safety(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let route_id = payload["route_id"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Missing route_id"))?;

        register_for_safety_checks(
            self.route_repo.as_ref(),
            &self.route_verifier_client,
            uuid::Uuid::parse_str(route_id)?,
        )
        .await
    }

    /// Process verify domain message: register the domain with
    /// domain-verifier (idempotent — a no-op if it's already registered)
    /// and trigger an immediate DNS check rather than waiting for
    /// domain-verifier's next poll cycle. The result comes back
    /// asynchronously via the `domain.state.changed` RabbitMQ consumer
    /// (see `rabbitmq_consumer.rs`), which updates `route_domains` directly.
    async fn process_verify_domain(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let domain_id_str = payload["domain_id"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Missing domain_id"))?;

        let domain_id = uuid::Uuid::parse_str(domain_id_str)?;

        let domain = self
            .domain_repo
            .get_by_id(domain_id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Domain not found: {}", domain_id_str))?;

        self.domain_verifier_client
            .register_domain(&domain)
            .await?;

        self.domain_verifier_client
            .trigger_verification(domain_id_str)
            .await?;

        info!("Submitted domain {} ({}) to domain-verifier", domain.name, domain_id_str);
        Ok(())
    }

    /// Process delete route safety check message: remove the route from
    /// route-verifier now that it no longer exists.
    async fn process_delete_route_safety_check(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let route_id = payload["route_id"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Missing route_id"))?;

        self.route_verifier_client.remove_route(route_id).await?;

        info!("Removed route {} from route-verifier", route_id);
        Ok(())
    }

    /// Remove a deleted domain from domain-verifier.
    async fn process_remove_domain_verification(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let domain_id = payload["domain_id"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Missing domain_id"))?;

        self.domain_verifier_client.remove_domain(domain_id).await?;

        info!("Removed domain {} from domain-verifier", domain_id);
        Ok(())
    }

    /// Send the conversion as it is now, so a delayed message never carries
    /// an outdated definition.
    async fn process_propagate_conversion(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let id = |field: &str| -> anyhow::Result<uuid::Uuid> {
            Ok(serde_json::from_value(payload[field].clone())?)
        };

        match self.conversion_repo.get(id("workspace_id")?, id("conversion_id")?).await? {
            Some(conversion) => self.click_router.put_conversion(&conversion).await,
            None => {
                let public_key: String = serde_json::from_value(payload["public_key"].clone())?;
                self.click_router.delete_conversion(&public_key).await
            }
        }
    }

    /// Apply an owner's current entitlements to what they have.
    async fn process_reconcile_entitlements(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let owner_id = payload["owner_id"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Missing owner_id"))?;
        self.plan_enforcement.reconcile(owner_id).await?;
        Ok(())
    }

    /// Re-send a domain's routes after its plan suspension changed.
    async fn process_sync_domain_routes(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let domain_id: uuid::Uuid = serde_json::from_value(payload["domain_id"].clone())?;
        self.route_service.sync_domain_routes(domain_id).await?;
        Ok(())
    }

    async fn process_sync_route(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let route_id: uuid::Uuid = serde_json::from_value(payload["route_id"].clone())?;
        self.route_service.sync_route(route_id).await?;
        Ok(())
    }

    async fn process_reconcile_owner_block(&self, payload: &serde_json::Value) -> anyhow::Result<()> {
        let user_id: String = serde_json::from_value(payload["user_id"].clone())?;
        self.route_service.sync_owner_routes(&user_id).await?;
        Ok(())
    }

    /// Expire any pending invitations past their expiry date.
    async fn expire_overdue_invitations(&self) {
        match self.invitation_repo.expire_overdue().await {
            Ok(count) => {
                if count > 0 {
                    info!("Expired {} overdue workspace invitations", count);
                }
            }
            Err(e) => {
                error!("Failed to expire overdue invitations: {}", e);
            }
        }
    }

    /// Clean up old completed messages.
    async fn cleanup_old_messages(&self) {
        match self.outbox_repo.cleanup_completed(7).await {
            Ok(count) => {
                if count > 0 {
                    info!("Cleaned up {} old outbox messages", count);
                }
            }
            Err(e) => {
                error!("Failed to cleanup old outbox messages: {}", e);
            }
        }
    }
}

/// Bring route-verifier up to date with a route's current destinations.
async fn register_for_safety_checks(
    route_repo: &dyn RouteRepository,
    route_verifier: &RouteVerifierClient,
    route_id: uuid::Uuid,
) -> anyhow::Result<()> {
    // Deleted since the message was queued. Retrying can't succeed, and the
    // deletion has its own message.
    let Some(route) = route_repo.get_by_id(route_id).await? else {
        return Ok(());
    };
    let id = route_id.to_string();
    let destinations: Vec<String> = route.web_destinations().into_iter().map(str::to_string).collect();

    if destinations.is_empty() {
        // Otherwise the verifier would keep checking the former ones.
        return route_verifier.remove_route(&id).await;
    }

    route_verifier
        .register_route(
            &id,
            &route.link,
            destinations,
            route.properties.owner_id.clone(),
            Some(route.properties.workspace_id.to_string()),
        )
        .await?;
    info!("Registered route {} with route-verifier for safety checks", id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::{Route, RouteProperties};
    use crate::domain::traits::MockRouteRepository;
    use crate::settings::RouteVerifierSettings;
    use wiremock::matchers::any;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Process a check for `route` and return the result and the requests sent.
    async fn register(route: Option<Route>, status: u16) -> (anyhow::Result<()>, Vec<wiremock::Request>) {
        let server = MockServer::start().await;
        Mock::given(any()).respond_with(ResponseTemplate::new(status)).mount(&server).await;
        let client =
            RouteVerifierClient::new(&RouteVerifierSettings { base_url: server.uri(), timeout_ms: 5000 }).unwrap();
        let id = route.as_ref().map_or_else(uuid::Uuid::new_v4, |r| r.id);
        let mut repo = MockRouteRepository::new();
        repo.expect_get_by_id().returning(move |_| Ok(route.clone()));

        let result = register_for_safety_checks(&repo, &client, id).await;
        (result, server.received_requests().await.unwrap())
    }

    fn route(dest: Option<&str>) -> Route {
        Route::new("main".into(), "abc".into(), dest.map(str::to_string), RouteProperties::default())
    }

    #[tokio::test]
    async fn registers_main_and_conditional_destinations() {
        let mut route = route(Some("https://main.example.com"));
        route.policy = serde_json::from_value(serde_json::json!({
            "type": "Conditional",
            "conditions": [
                { "key": "a", "condition": {}, "dest": "https://condition.example.com" },
                { "key": "b", "condition": {}, "dest": "myapp://open" },
            ],
        }))
        .unwrap();

        let (result, requests) = register(Some(route), 200).await;

        result.unwrap();
        assert_eq!(requests.len(), 1);
        let body: serde_json::Value = requests[0].body_json().unwrap();
        assert_eq!(
            body["destinations"],
            serde_json::json!(["https://condition.example.com", "https://main.example.com"])
        );
    }

    #[tokio::test]
    async fn route_without_web_destinations_is_removed() {
        let route = route(Some("myapp://open"));
        let id = route.id;
        let (result, requests) = register(Some(route), 200).await;

        result.unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method.as_str(), "DELETE");
        assert_eq!(requests[0].url.path(), format!("/v1/routes/{id}"));
    }

    #[tokio::test]
    async fn deleted_route_is_done() {
        let (result, requests) = register(None, 500).await;
        result.unwrap();
        assert!(requests.is_empty());
    }

    #[tokio::test]
    async fn verifier_failure_is_an_error_so_it_is_retried() {
        assert!(register(Some(route(Some("https://example.com"))), 500).await.0.is_err());
    }
}
