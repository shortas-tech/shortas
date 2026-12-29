use chrono::{Duration, Utc};
use std::sync::Arc;
use tokio::time::interval;
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};

use crate::adapters::api::app_state::AppState;
use crate::adapters::rabbitmq::messages::DomainStateChangedMessage;
use crate::core::CHECK_LIMIT;
use crate::model::VerificationStatus;
use crate::settings::WorkerSettings;

pub struct VerificationWorker {
    app_state: Arc<AppState>,
    settings: WorkerSettings,
}

impl VerificationWorker {
    pub fn new(app_state: Arc<AppState>, settings: WorkerSettings) -> Self {
        Self { app_state, settings }
    }

    /// Checks what is due until `stop` is cancelled, and finishes the check it
    /// is working on.
    pub async fn run(self, stop: CancellationToken) {
        info!(
            "Verification worker started (interval: {}s, batch size: {})",
            self.settings.check_interval_seconds, self.settings.batch_size
        );

        let mut ticker =
            interval(std::time::Duration::from_secs(self.settings.check_interval_seconds));

        loop {
            if stop.run_until_cancelled(ticker.tick()).await.is_none() {
                return;
            }
            self.process_batch(&stop).await;
        }
    }

    async fn process_batch(&self, stop: &CancellationToken) {
        let now = Utc::now();

        let domains = match self
            .app_state
            .domain_store
            .get_domains_for_verification(now, self.settings.batch_size)
            .await
        {
            Ok(d) => d,
            Err(e) => {
                error!("Failed to get domains for verification: {}", e);
                return;
            }
        };

        if domains.is_empty() {
            return;
        }

        info!("Processing {} domains for verification", domains.len());

        for due in domains {
            if stop.is_cancelled() {
                return;
            }
            let now = Utc::now();
            let mut domain = match self.app_state.domain_store.take_for_check(&due.id, now, now + CHECK_LIMIT).await {
                Ok(Some(domain)) => domain,
                // Another copy has it, or it was changed or removed.
                Ok(None) => continue,
                Err(e) => {
                    error!("Failed to take domain {}: {}", due.id, e);
                    continue;
                }
            };
            let taken_until = domain.next_check_at;
            let result = self.app_state.dns_verifier.verify(&domain).await;

            let previous_status = domain.status.clone();
            domain.status = result.status.clone();
            domain.verification_reason = result.reason.clone();
            domain.last_check_at = Some(Utc::now());

            // Set next check time based on result
            let recheck_minutes = match result.status {
                VerificationStatus::Verified => self.settings.recheck_interval_minutes,
                VerificationStatus::Failed | VerificationStatus::Pending => {
                    self.settings.failed_recheck_interval_minutes
                }
            };
            domain.next_check_at = Some(Utc::now() + Duration::minutes(recheck_minutes));

            // Update domain in store
            match self.app_state.domain_store.finish_check(&domain, taken_until).await {
                Ok(true) => {}
                Ok(false) => {
                    info!("Domain {} changed during its check, ignoring the result", domain.id);
                    continue;
                }
                Err(e) => {
                    error!("Failed to update domain {}: {}", domain.id, e);
                    continue;
                }
            }

            // Always publish state after verification
            if let Some(ref publisher) = self.app_state.rabbitmq_publisher {
                publisher
                    .publish_domain_state_changed(&DomainStateChangedMessage {
                        domain_id: domain.id.clone(),
                        domain_name: domain.name.clone(),
                        owner_id: domain.owner_id.clone(),
                        status: domain.status.clone(),
                        verification_reason: domain.verification_reason.to_string(),
                        last_check_at: domain.last_check_at.map(|dt| dt.timestamp_millis()),
                        next_check_at: domain.next_check_at.map(|dt| dt.timestamp_millis()),
                    })
                    .await;
            } else {
                warn!("RabbitMQ publisher not available, cannot publish domain state change");
            }

            info!(
                "Domain {} ({}) verification complete: {:?} -> {:?}",
                domain.name, domain.id, previous_status, domain.status
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::sync::Mutex;

    use salvo::prelude::*;
    use salvo::test::TestClient;

    use super::*;
    use crate::core::domain_store::tests::InMemoryDomainStore;
    use crate::core::{register_domain, DomainStore};
    use crate::dns::{DnsLookup, DnsVerifier, LookupError};
    use crate::model::Domain;
    use crate::settings::DnsSettings;

    /// Answers with `challenge` as it was when asked, after `delay`, and keeps
    /// the names it was asked for.
    #[derive(Clone, Default)]
    struct Dns {
        challenge: Arc<Mutex<String>>,
        delay: std::time::Duration,
        asked: Arc<Mutex<Vec<String>>>,
    }

    #[async_trait::async_trait]
    impl DnsLookup for Dns {
        async fn txt(&self, name: &str) -> Result<Vec<String>, LookupError> {
            self.asked.lock().unwrap().push(name.to_string());
            let answer = self.challenge.lock().unwrap().clone();
            tokio::time::sleep(self.delay).await;
            Ok(vec![answer])
        }
        async fn ipv4(&self, _: &str) -> Result<Vec<Ipv4Addr>, LookupError> {
            Ok(vec![Ipv4Addr::LOCALHOST])
        }
        async fn ipv6(&self, _: &str) -> Result<Vec<Ipv6Addr>, LookupError> {
            Err(LookupError::NoRecords)
        }
    }

    fn worker(store: &InMemoryDomainStore, dns: &Dns) -> VerificationWorker {
        let settings =
            DnsSettings { txt_record_name: "_c".into(), allowed_ipv4: vec!["127.0.0.1".into()], allowed_ipv6: vec![] };
        let verifier = DnsVerifier::with_lookup(&settings, Arc::new(dns.clone()));
        VerificationWorker::new(
            Arc::new(AppState::new(Box::new(store.clone()), None, verifier, settings)),
            WorkerSettings {
                check_interval_seconds: 60,
                batch_size: 100,
                recheck_interval_minutes: 30,
                failed_recheck_interval_minutes: 5,
            },
        )
    }

    fn domain(id: &str, challenge: &str) -> Domain {
        Domain {
            txt_challenge_value: Some(challenge.into()),
            ..Domain::new(id.into(), format!("{id}.example.com"), "o".into())
        }
    }

    #[tokio::test]
    async fn two_copies_share_the_due_domains() {
        let (store, dns) = (InMemoryDomainStore::default(), Dns::default());
        for n in 0..100 {
            store.store_domain(&domain(&format!("d{n}"), "x")).await.unwrap();
        }
        let copies = [worker(&store, &dns), worker(&store, &dns)];

        let stop = CancellationToken::new();
        tokio::join!(copies[0].process_batch(&stop), copies[1].process_batch(&stop));

        let mut asked = dns.asked.lock().unwrap().clone();
        assert_eq!(asked.len(), 100);
        asked.sort();
        asked.dedup();
        assert_eq!(asked.len(), 100, "a domain was checked twice");
        assert!(store.domains.lock().unwrap().values().all(|d| d.last_check_at.is_some()));
    }

    #[tokio::test]
    async fn a_domain_registered_again_during_its_check_stays_due() {
        let store = InMemoryDomainStore::default();
        let dns = Dns { delay: std::time::Duration::from_millis(300), ..Default::default() };
        *dns.challenge.lock().unwrap() = "new".into();
        store.store_domain(&domain("d", "old")).await.unwrap();
        let worker = worker(&store, &dns);

        let stop = CancellationToken::new();
        let again = async {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            register_domain(&store, domain("d", "new")).await.unwrap();
        };
        tokio::join!(worker.process_batch(&stop), again);
        let found = store.get_domain("d").await.unwrap().unwrap();
        assert_eq!((found.status, found.txt_challenge_value.as_deref()), (VerificationStatus::Pending, Some("new")));

        worker.process_batch(&stop).await;
        assert_eq!(store.get_domain("d").await.unwrap().unwrap().status, VerificationStatus::Verified);
    }

    /// The owner adds the record while a copy is checking, and asks again.
    #[tokio::test]
    async fn a_check_the_owner_asks_for_is_made_at_once_and_counts() {
        let store = InMemoryDomainStore::default();
        let slow = Dns { delay: std::time::Duration::from_millis(500), ..Default::default() };
        let fast = Dns { challenge: Arc::new(Mutex::new("x".into())), ..Default::default() };
        store.store_domain(&domain("d", "x")).await.unwrap();
        let (background, api) = (worker(&store, &slow), worker(&store, &fast));

        struct State(Arc<AppState>);
        #[async_trait]
        impl Handler for State {
            async fn handle(&self, _: &mut Request, depot: &mut Depot, _: &mut Response, _: &mut FlowCtrl) {
                depot.insert_typed(self.0.clone());
            }
        }
        let routes = crate::adapters::api::routes::domain_controller::api_routes();
        let service = Service::new(Router::new().hoop(State(api.app_state.clone())).push(routes));

        let stop = CancellationToken::new();
        let owner = async {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            let taken = store.get_domain("d").await.unwrap().unwrap().next_check_at.unwrap();
            assert!(taken > Utc::now() + Duration::minutes(9), "wasn't taken yet");
            let response = TestClient::post("http://localhost/domains/d/verify").send(&service).await;
            assert_eq!(response.status_code, Some(StatusCode::OK));
            assert_eq!(store.get_domain("d").await.unwrap().unwrap().status, VerificationStatus::Verified);
        };
        tokio::join!(background.process_batch(&stop), owner);

        let found = store.get_domain("d").await.unwrap().unwrap();
        assert_eq!(found.status, VerificationStatus::Verified, "the older result replaced the newer one");
    }
}
