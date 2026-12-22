use std::sync::Arc;

use crate::adapters::rabbitmq::{ResultPublisher, RouteStatusChangedMessage};
use crate::adapters::safe_browsing::SafeBrowsingClient;
use crate::core::RouteStore;

#[derive(Clone)]
pub struct AppState {
    pub route_store: Box<dyn RouteStore + Send + Sync>,
    pub publisher: Option<Arc<dyn ResultPublisher>>,
    pub safe_browsing_client: SafeBrowsingClient,
}

impl AppState {
    pub fn new(
        route_store: Box<dyn RouteStore + Send + Sync>,
        publisher: Option<Arc<dyn ResultPublisher>>,
        safe_browsing_client: SafeBrowsingClient,
    ) -> Self {
        AppState {
            route_store,
            publisher,
            safe_browsing_client,
        }
    }

    pub async fn publish(&self, message: &RouteStatusChangedMessage) {
        if let Some(publisher) = &self.publisher {
            publisher.publish_route_status_changed(message).await;
        }
    }
}
