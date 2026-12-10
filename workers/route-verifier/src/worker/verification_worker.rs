use chrono::{Duration, Utc};
use std::sync::Arc;
use tokio::time::interval;
use tracing::{error, info, warn};

use crate::adapters::api::app_state::AppState;
use crate::adapters::rabbitmq::messages::RouteStatusChangedMessage;
use crate::settings::WorkerSettings;

pub struct VerificationWorker {
    app_state: Arc<AppState>,
    settings: WorkerSettings,
}

impl VerificationWorker {
    pub fn new(app_state: Arc<AppState>, settings: WorkerSettings) -> Self {
        Self { app_state, settings }
    }

    pub async fn run(self) {
        info!(
            "Route verification worker started (interval: {}s, batch size: {})",
            self.settings.check_interval_seconds, self.settings.batch_size
        );

        let mut ticker =
            interval(std::time::Duration::from_secs(self.settings.check_interval_seconds));

        loop {
            ticker.tick().await;
            self.process_batch().await;
        }
    }

    async fn process_batch(&self) {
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

        for route in routes {
            let route_id = &route.id;

            // Check all destinations against Safe Browsing
            if route.destinations.is_empty() {
                warn!("Route {} has no destinations, skipping", route_id);
                self.update_route_timestamps(route_id, false).await;
                continue;
            }

            let result = self
                .app_state
                .safe_browsing_client
                .check_urls(&route.destinations)
                .await;

            // Destinations changed since the batch was read: the result is about
            // the old ones, and the route is already due again for the new ones.
            match self.app_state.route_store.get_route(route_id).await {
                Ok(Some(current)) if current.destinations == route.destinations => {}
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

            let previous_status = route.status.clone();
            let was_blocked = route.is_blocked();

            if !result.is_safe {
                // URL is unsafe - block the route
                let threat_type = result.first_threat_type().unwrap_or("UNKNOWN");
                let threat_url = result.first_threat_url();
                let reason = format!("Safe Browsing: {}", threat_type);

                info!(
                    "Route {} ({}) flagged as unsafe: {} - blocking",
                    route_id, route.link, reason
                );

                // Update local status in route-verifier's collection
                if let Err(e) = self
                    .app_state
                    .route_store
                    .update_route_status(route_id, "Blocked", Some(&reason))
                    .await
                {
                    error!("Failed to update route status {}: {}", route_id, e);
                }

                // Publish status change to RabbitMQ
                // - Management API consumes this to update PostgreSQL and sync to click-router
                // - Click-router can also consume this directly to update its cache
                if let Some(ref publisher) = self.app_state.rabbitmq_publisher {
                    let next_check = Utc::now()
                        + Duration::hours(self.settings.blocked_recheck_interval_hours);

                    publisher
                        .publish_route_status_changed(&RouteStatusChangedMessage {
                            route_id: route_id.clone(),
                            link: route.link.clone(),
                            owner_id: route.owner_id.clone(),
                            workspace_id: route.workspace_id.clone(),
                            previous_status,
                            new_status: "Blocked".to_string(),
                            blocked_reason: Some(reason.clone()),
                            threat_type: Some(threat_type.to_string()),
                            threat_url: threat_url.map(|s| s.to_string()),
                            checked_at: Utc::now().timestamp_millis(),
                            next_check_at: Some(next_check.timestamp_millis()),
                        })
                        .await;
                }

                // Update safety check timestamps (blocked routes are rechecked more frequently)
                self.update_route_timestamps(route_id, true).await;
            } else {
                // URL is safe
                if was_blocked {
                    // Route was previously blocked but is now safe - could auto-unblock here
                    // For now, we just update the timestamps and let manual review handle unblocking
                    info!(
                        "Route {} ({}) was blocked but is now safe - manual review required",
                        route_id, route.link
                    );
                }

                // Update safety check timestamps (safe routes are rechecked less frequently)
                self.update_route_timestamps(route_id, false).await;
            }

            info!(
                "Route {} ({}) verification complete (safe: {})",
                route_id, route.link, result.is_safe
            );
        }
    }

    async fn update_route_timestamps(&self, route_id: &str, is_blocked: bool) {
        let now = Utc::now();
        let recheck_hours = if is_blocked {
            self.settings.blocked_recheck_interval_hours
        } else {
            self.settings.recheck_interval_hours
        };
        let next_check = now + Duration::hours(recheck_hours);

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
    use crate::test_support::{MemoryRouteStore, SafeBrowsingMock};

    fn worker(store: &MemoryRouteStore, safe_browsing: &SafeBrowsingMock) -> VerificationWorker {
        let client = SafeBrowsingClient::new(&SafeBrowsingSettings {
            base_url: safe_browsing.uri(),
            timeout_seconds: 5,
            self_test_url: SafeBrowsingMock::TEST_URL.to_string(),
        });
        VerificationWorker::new(
            Arc::new(AppState::new(Box::new(store.clone()), None, client)),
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

        worker(&store, &safe_browsing).process_batch().await;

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

        worker.process_batch().await;

        let route = store.get("r");
        assert_eq!(route.status, "Active");
        assert_eq!((route.last_safety_check, route.next_safety_check), (None, None));

        // Once the lists are there, the same route is checked without any help.
        safe_browsing.flag(SafeBrowsingMock::TEST_URL).await;
        worker.process_batch().await;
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

        worker(&store, &safe_browsing).process_batch().await;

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
        tokio::join!(worker.process_batch(), change);
        assert_eq!(store.get("r").next_safety_check, None, "still due");

        worker.process_batch().await;
        assert_eq!(store.get("r").status, "Blocked");
    }

    #[tokio::test]
    async fn blocked_route_that_is_safe_again_stays_blocked() {
        let safe_browsing = SafeBrowsingMock::ready().await;
        let store = MemoryRouteStore::with(&[("r", &["https://example.com"])]);
        store.update_route_status("r", "Blocked", Some("Safe Browsing: MALWARE")).await.unwrap();

        worker(&store, &safe_browsing).process_batch().await;

        assert_eq!(store.get("r").status, "Blocked");
    }
}
