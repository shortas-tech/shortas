use std::sync::Arc;

use chrono::{DateTime, Utc};
use tracing::warn;

use crate::adapters::rabbitmq::{DomainStateChangedMessage, ResultPublisher};
use crate::core::DomainStore;
use crate::dns::DnsVerifier;
use crate::model::Domain;
use crate::settings::DnsSettings;

#[derive(Clone)]
pub struct AppState {
    pub domain_store: Box<dyn DomainStore + Send + Sync>,
    pub publisher: Option<Arc<dyn ResultPublisher>>,
    pub dns_verifier: DnsVerifier,
    pub dns_settings: DnsSettings,
}

impl AppState {
    pub fn new(
        domain_store: Box<dyn DomainStore + Send + Sync>,
        publisher: Option<Arc<dyn ResultPublisher>>,
        dns_verifier: DnsVerifier,
        dns_settings: DnsSettings,
    ) -> Self {
        AppState {
            domain_store,
            publisher,
            dns_verifier,
            dns_settings,
        }
    }

    /// Whether results can be published now, or needn't be.
    pub async fn can_publish(&self) -> bool {
        match &self.publisher {
            Some(publisher) => publisher.is_ready().await,
            None => true,
        }
    }

    /// Publishes a check's result, which must be stored with `held_until` as
    /// the domain's next check. That time is replaced by the one in `checked`
    /// once the result is published, or by now if it can't be. So a result
    /// that nobody heard of is never the last word, even after a crash.
    pub async fn publish_result(&self, checked: &Domain, held_until: DateTime<Utc>) -> anyhow::Result<()> {
        let mut finished = checked.clone();
        if let Some(publisher) = &self.publisher {
            if let Err(e) = publisher.publish_domain_state_changed(&DomainStateChangedMessage::from(checked)).await {
                warn!("Result for domain {} was not published, checking it again: {:#}", checked.id, e);
                finished.next_check_at = Some(Utc::now());
            }
        }
        // If it was changed or checked since, that decides about the next check.
        self.domain_store.finish_check(&finished, Some(held_until)).await?;
        Ok(())
    }
}
