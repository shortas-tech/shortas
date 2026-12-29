use chrono::{DateTime, Duration, Utc};
use std::sync::Arc;
use tokio::time::interval;
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};

use crate::adapters::api::app_state::AppState;
use crate::adapters::rabbitmq::messages::RouteStatusChangedMessage;
use crate::core::CHECK_LIMIT;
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
            "Route verification worker started (interval: {}s, batch size: {})",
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
        info!("Running verification batch at {}", now);

        let routes = match self
            .app_state
            .route_store
            .get_routes_for_verification(now, self.settings.batch_size)
            .await
        {
            Ok(r) => r,
            Err(e) => {
                error!("Failed to get routes for verification: {}", e);
                return;
            }
        };

        if routes.is_empty() {
            info!("No routes due for verification");
            return;
        }

        // Leave the routes as they are, so they stay due for the next round.
        if let Err(e) = self.app_state.safe_browsing_client.confirm_ready().await {
            error!(
                "Safe Browsing isn't ready, {} due routes not checked: {:#}. \
                 Check GSB_API_KEY and the safe-browsing logs",
                routes.len(),
                e
            );
            return;
        }

        info!("Processing {} routes for safety verification", routes.len());

        for due in routes {
            if stop.is_cancelled() {
                return;
            }
            if !self.app_state.can_publish().await {
                warn!("Not connected to RabbitMQ, the remaining routes stay due");
                return;
            }
            let now = Utc::now();
            let route = match self.app_state.route_store.take_for_check(&due.id, now, now + CHECK_LIMIT).await {
                Ok(Some(route)) => route,
                // Another copy has it, or it was changed or removed.
                Ok(None) => continue,
                Err(e) => {
                    error!("Failed to take route {}: {}", due.id, e);
                    continue;
                }
            };
            let route_id = &route.id;

            // Check all destinations against Safe Browsing
            if route.destinations.is_empty() {
                warn!("Route {} has no destinations, skipping", route_id);
                let now = Utc::now();
                self.update_route_timestamps(route_id, now, now + self.recheck_after(false)).await;
                continue;
            }

            let result = self
                .app_state
                .safe_browsing_client
                .check_urls(&route.destinations)
                .await;

            // Registered again or checked since it was taken: the result is
            // outdated, and new destinations are already due.
            match self.app_state.route_store.get_route(route_id).await {
                Ok(Some(current))
                    if current.next_safety_check == route.next_safety_check
                        && current.destinations == route.destinations => {}
                Ok(_) => continue,
                Err(e) => {
                    error!("Failed to re-read route {}: {}", route_id, e);
                    continue;
                }
            }

            let result = match result {
                Ok(r) => r,
                Err(e) => {
                    warn!("Check of route {} is incomplete, will retry: {:#}", route_id, e);
                    let retry_at = Utc::now() + Duration::minutes(self.settings.retry_interval_minutes);
                    if let Err(e) = self.app_state.route_store.postpone_safety_check(route_id, retry_at).await {
                        error!("Failed to schedule a retry for route {}: {}", route_id, e);
                    }
                    continue;
                }
            };

            let now = Utc::now();
            let next_check = now + self.recheck_after(!result.is_safe());
            let message = RouteStatusChangedMessage::new(&route, &result, now, next_check);

            if let Some(reason) = &message.blocked_reason {
                info!("Route {} ({}) flagged as unsafe: {} - blocking", route_id, route.link, reason);

                // Update local status in route-verifier's collection
                if let Err(e) = self
                    .app_state
                    .route_store
                    .update_route_status(route_id, "Blocked", Some(reason))
                    .await
                {
                    error!("Failed to update route status {}: {}", route_id, e);
                }
            }

            // The management API blocks the route, or learns that a blocked
            // one is safe again; unblocking is up to an administrator there.
            if let Err(e) = self.app_state.publish(&message).await {
                warn!("Result for route {} was not published, checking it again: {:#}", route_id, e);
                if let Err(e) = self.app_state.route_store.postpone_safety_check(route_id, now).await {
                    error!("Failed to schedule another check of route {}: {}", route_id, e);
                }
                continue;
            }
            self.update_route_timestamps(route_id, now, next_check).await;

            info!(
                "Route {} ({}) verification complete (safe: {})",
                route_id, route.link, result.is_safe()
            );
        }
    }

    /// Blocked routes are rechecked more often than safe ones.
    fn recheck_after(&self, is_blocked: bool) -> Duration {
        Duration::hours(if is_blocked {
            self.settings.blocked_recheck_interval_hours
        } else {
            self.settings.recheck_interval_hours
        })
    }

    async fn update_route_timestamps(&self, route_id: &str, now: DateTime<Utc>, next_check: DateTime<Utc>) {
        if let Err(e) = self
            .app_state
            .route_store
            .update_safety_check_timestamps(route_id, now, next_check)
            .await
        {
            error!(
                "Failed to update safety check timestamps for route {}: {}",
                route_id, e
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::safe_browsing::SafeBrowsingClient;
    use crate::core::RouteStore;
    use crate::settings::SafeBrowsingSettings;
    use crate::test_support::{MemoryRouteStore, Outage, RecordingPublisher, SafeBrowsingMock};

    fn worker(store: &MemoryRouteStore, safe_browsing: &SafeBrowsingMock) -> VerificationWorker {
        publishing_worker(store, safe_browsing, &RecordingPublisher::default())
    }

    fn publishing_worker(
        store: &MemoryRouteStore,
        safe_browsing: &SafeBrowsingMock,
        publisher: &RecordingPublisher,
    ) -> VerificationWorker {
        let client = SafeBrowsingClient::new(&SafeBrowsingSettings {
            base_url: safe_browsing.uri(),
            timeout_seconds: 5,
            self_test_url: SafeBrowsingMock::TEST_URL.to_string(),
        });
        VerificationWorker::new(
            Arc::new(AppState::new(Box::new(store.clone()), Some(Arc::new(publisher.clone())), client)),
            WorkerSettings {
                check_interval_seconds: 300,
                batch_size: 100,
                recheck_interval_hours: 24,
                blocked_recheck_interval_hours: 1,
                retry_interval_minutes: 5,
            },
        )
    }

    fn minutes_until(timestamp: Option<i64>) -> i64 {
        (timestamp.unwrap() - Utc::now().timestamp_millis() + 30_000) / 60_000
    }

    #[tokio::test]
    async fn blocks_unsafe_routes_and_passes_safe_ones() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        safe_browsing.flag("https://bad.example.com").await;
        let store = MemoryRouteStore::with(&[
            ("good", &["https://good.example.com"]),
            ("bad", &["https://good.example.com", "https://bad.example.com"]),
        ]);

        worker(&store, &safe_browsing).process_batch(&CancellationToken::new()).await;

        let good = store.get("good");
        assert_eq!(good.status, "Active");
        assert!(good.last_safety_check.is_some());
        assert_eq!(minutes_until(good.next_safety_check), 24 * 60);
        let bad = store.get("bad");
        assert_eq!(bad.status, "Blocked");
        assert_eq!(bad.blocked_reason.as_deref(), Some("Safe Browsing: MALWARE"));
        assert_eq!(minutes_until(bad.next_safety_check), 60);
    }

    #[tokio::test]
    async fn changes_nothing_while_safe_browsing_is_not_ready() {
        // Answers "not found" to everything, as with an invalid API key.
        let safe_browsing = SafeBrowsingMock::without_lists().await;
        let store = MemoryRouteStore::with(&[("r", &["https://example.com"])]);
        let worker = worker(&store, &safe_browsing);

        worker.process_batch(&CancellationToken::new()).await;

        let route = store.get("r");
        assert_eq!(route.status, "Active");
        assert_eq!((route.last_safety_check, route.next_safety_check), (None, None));

        // Once the lists are there, the same route is checked without any help.
        safe_browsing.flag(SafeBrowsingMock::TEST_URL).await;
        worker.process_batch(&CancellationToken::new()).await;
        assert!(store.get("r").last_safety_check.is_some());
    }

    #[tokio::test]
    async fn retries_an_incomplete_check_soon_and_still_checks_other_routes() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        safe_browsing.fail("https://broken.example.com").await;
        let store = MemoryRouteStore::with(&[
            ("a-broken", &["https://broken.example.com"]),
            ("b-good", &["https://good.example.com"]),
        ]);

        worker(&store, &safe_browsing).process_batch(&CancellationToken::new()).await;

        let broken = store.get("a-broken");
        assert_eq!(broken.status, "Active");
        assert_eq!(broken.last_safety_check, None);
        assert_eq!(minutes_until(broken.next_safety_check), 5);
        assert!(store.get("b-good").last_safety_check.is_some());
    }

    #[tokio::test]
    async fn result_for_old_destinations_does_not_count_for_new_ones() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        safe_browsing.flag("https://bad.example.com").await;
        safe_browsing.delay("https://slow.example.com", std::time::Duration::from_millis(500)).await;
        let store = MemoryRouteStore::with(&[("r", &["https://slow.example.com"])]);
        let worker = worker(&store, &safe_browsing);

        // The route is registered again with a new destination during the lookup.
        let mut changed = store.get("r");
        changed.destinations = vec!["https://bad.example.com".to_string()];
        let change = async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            store.store_route(&changed).await.unwrap();
        };
        let stop = CancellationToken::new();
        tokio::join!(worker.process_batch(&stop), change);
        assert_eq!(store.get("r").next_safety_check, None, "still due");

        worker.process_batch(&CancellationToken::new()).await;
        assert_eq!(store.get("r").status, "Blocked");
    }

    #[tokio::test]
    async fn blocked_route_that_is_safe_again_stays_blocked() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        let store = MemoryRouteStore::with(&[("r", &["https://example.com"])]);
        store.update_route_status("r", "Blocked", Some("Safe Browsing: MALWARE")).await.unwrap();

        worker(&store, &safe_browsing).process_batch(&CancellationToken::new()).await;

        assert_eq!(store.get("r").status, "Blocked");
    }

    #[tokio::test]
    async fn every_completed_check_is_published_once() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        safe_browsing.flag("https://bad.example.com").await;
        safe_browsing.flag("https://worse.example.com").await;
        safe_browsing.fail("https://broken.example.com").await;
        let store = MemoryRouteStore::with(&[
            ("a-bad", &["https://bad.example.com", "https://worse.example.com"]),
            ("b-broken", &["https://broken.example.com"]),
            ("c-good", &["https://good.example.com"]),
        ]);
        let publisher = RecordingPublisher::default();

        publishing_worker(&store, &safe_browsing, &publisher).process_batch(&CancellationToken::new()).await;

        assert_eq!(publisher.sent(), [("a-bad".into(), "Blocked".into(), 2), ("c-good".into(), "Safe".into(), 0)]);
    }

    #[tokio::test]
    async fn two_copies_share_the_due_routes() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        let ids: Vec<String> = (0..100).map(|n| format!("r{n:02}")).collect();
        let routes: Vec<(&str, &[&str])> = ids.iter().map(|id| (id.as_str(), &["https://example.com"][..])).collect();
        let store = MemoryRouteStore::with(&routes);
        let publisher = RecordingPublisher::default();
        let copies = [(); 2].map(|_| publishing_worker(&store, &safe_browsing, &publisher));

        let stop = CancellationToken::new();
        tokio::join!(copies[0].process_batch(&stop), copies[1].process_batch(&stop));

        let mut sent: Vec<_> = publisher.sent().into_iter().map(|(id, ..)| id).collect();
        sent.sort();
        assert_eq!(sent, ids);
    }

    #[tokio::test]
    async fn a_result_is_ignored_when_the_route_was_checked_meanwhile() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        safe_browsing.delay("https://slow.example.com", std::time::Duration::from_millis(500)).await;
        let store = MemoryRouteStore::with(&[("r", &["https://slow.example.com"])]);
        let publisher = RecordingPublisher::default();
        let worker = publishing_worker(&store, &safe_browsing, &publisher);

        let next = Utc::now() + Duration::hours(1);
        let checked = async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            store.update_safety_check_timestamps("r", Utc::now(), next).await.unwrap();
        };
        let stop = CancellationToken::new();
        tokio::join!(worker.process_batch(&stop), checked);

        assert!(publisher.sent().is_empty());
        assert_eq!(store.get("r").next_safety_check, Some(next.timestamp_millis()));
    }

    #[tokio::test]
    async fn results_wait_for_rabbitmq() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        safe_browsing.flag("https://bad.example.com").await;
        let store = MemoryRouteStore::with(&[("r", &["https://bad.example.com"])]);
        let publisher = RecordingPublisher::default();
        let worker = publishing_worker(&store, &safe_browsing, &publisher);
        let stop = CancellationToken::new();

        publisher.set(Outage::Known);
        worker.process_batch(&stop).await;
        assert_eq!(store.get("r").next_safety_check, None, "was taken");

        publisher.set(Outage::Unnoticed);
        worker.process_batch(&stop).await;
        let route = store.get("r");
        assert_eq!((route.last_safety_check, minutes_until(route.next_safety_check)), (None, 0), "isn't due");
        assert!(publisher.sent().is_empty());

        publisher.set(Outage::None);
        worker.process_batch(&stop).await;
        assert_eq!(publisher.sent(), [("r".into(), "Blocked".into(), 1)]);
        assert_eq!(minutes_until(store.get("r").next_safety_check), 60);
    }
}
