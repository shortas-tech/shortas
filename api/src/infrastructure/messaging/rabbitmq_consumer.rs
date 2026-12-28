//! RabbitMQ consumer for processing async messages.

use chrono::{DateTime, Utc};
use futures::StreamExt;
use lapin::{
    options::{
        BasicAckOptions, BasicConsumeOptions, BasicNackOptions, ExchangeDeclareOptions,
        QueueBindOptions, QueueDeclareOptions,
    },
    types::FieldTable,
    Channel, Connection, ConnectionProperties, Consumer, ExchangeKind,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::broadcast;
use tracing::{error, info, warn};

use crate::domain::entities::{Finding, Findings, SafetyCheck, SafetyVerdict};
use crate::domain::traits::{DomainRepository, RouteSafetyRepository};
use crate::settings::RabbitMqSettings;

/// Domain verification message, matching domain-verifier's
/// `DomainStateChangedMessage` wire format. Unused fields are kept out so a
/// field rename on either side fails loudly instead of silently mismatching.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainVerificationMessage {
    pub domain_id: String,
    pub status: String,
    pub verification_reason: String,
    /// Milliseconds since the epoch; absent or null when none is scheduled.
    #[serde(default)]
    pub next_check_at: Option<i64>,
}

/// Stores the result of a domain's check. A message for an id that isn't a
/// UUID is ignored.
async fn apply_domain_status(domains: &dyn DomainRepository, msg: &DomainVerificationMessage) -> crate::domain::entities::Result<()> {
    let Ok(domain_id) = uuid::Uuid::parse_str(&msg.domain_id) else {
        return Ok(());
    };
    // domain-verifier serializes its status as lowercase
    // ("verified"/"failed"/"pending" via #[serde(rename_all = "snake_case")]),
    // but DomainVerificationStatus::from_str only recognizes the capitalized
    // form used elsewhere in this app - anything else silently falls back to
    // "Pending". Normalize here.
    let status = match msg.status.to_lowercase().as_str() {
        "verified" => "Verified",
        "failed" => "Failed",
        _ => "Pending",
    };
    let next_check = msg.next_check_at.and_then(chrono::DateTime::from_timestamp_millis);
    domains.update_verification_status(domain_id, status, &msg.verification_reason, next_check).await
}

/// Result of a safety check, matching route-verifier's
/// `RouteStatusChangedMessage` wire format. Unused fields are kept out so a
/// field rename on either side fails loudly instead of silently mismatching.
#[derive(Debug, Clone, Deserialize)]
pub struct RouteStatusMessage {
    pub route_id: String,
    /// `Blocked` or, for a check that found nothing, `Safe`.
    pub new_status: String,
    pub blocked_reason: Option<String>,
    /// Absent from an older route-verifier, which names one threat below.
    pub findings: Option<Findings>,
    pub threat_type: Option<String>,
    pub threat_url: Option<String>,
    /// Milliseconds since the epoch.
    pub checked_at: Option<i64>,
}

impl RouteStatusMessage {
    /// `None` for a status this version doesn't know.
    fn into_check(self) -> Option<SafetyCheck> {
        let verdict = match self.new_status.as_str() {
            "Safe" => SafetyVerdict::Safe,
            "Blocked" => {
                let reason = self.blocked_reason.unwrap_or_else(|| "Safe Browsing".to_string());
                match self.findings.filter(|f| !f.is_empty()) {
                    Some(findings) => SafetyVerdict::Unsafe { reason, findings, complete: true },
                    None => {
                        let named = self.threat_url.zip(self.threat_type);
                        let findings = named.map(|(url, threat)| Finding { url, threat }).into_iter().collect();
                        SafetyVerdict::Unsafe { reason, findings, complete: false }
                    }
                }
            }
            _ => return None,
        };
        let checked_at = self.checked_at.and_then(DateTime::from_timestamp_millis).unwrap_or_else(Utc::now);
        Some(SafetyCheck { checked_at, verdict })
    }
}

/// What to do with a message once it was handled.
#[derive(Debug, PartialEq)]
enum Handled {
    Done,
    Unreadable,
    Retry,
}

/// Apply one result. The router is told through the outbox.
async fn handle_route_status(routes: &dyn RouteSafetyRepository, data: &[u8]) -> Handled {
    let message = match serde_json::from_slice::<RouteStatusMessage>(data) {
        Ok(message) => message,
        Err(e) => {
            warn!("Failed to parse route status message: {}", e);
            return Handled::Unreadable;
        }
    };
    let Ok(route_id) = uuid::Uuid::parse_str(&message.route_id) else {
        warn!("Ignoring the check of a route with a malformed id: {}", message.route_id);
        return Handled::Done;
    };
    if message.new_status == "Blocked" {
        info!("Processing route status: {:?}", message);
    }
    let Some(check) = message.into_check() else { return Handled::Done };
    match routes.apply(route_id, &check).await {
        Ok(()) => Handled::Done,
        Err(e) => {
            error!("Failed to apply a safety check of route {}: {}", route_id, e);
            Handled::Retry
        }
    }
}

/// RabbitMQ consumer service.
pub struct RabbitMqConsumer {
    connection: Connection,
    settings: RabbitMqSettings,
}

impl RabbitMqConsumer {
    /// Create a new RabbitMQ consumer.
    pub async fn new(settings: &RabbitMqSettings) -> anyhow::Result<Self> {
        let connection = Connection::connect(&settings.url, ConnectionProperties::default()).await?;

        Ok(Self {
            connection,
            settings: settings.clone(),
        })
    }

    /// Create a channel, declare a durable queue, and bind it to the given
    /// fanout exchange. The publishers (domain-verifier, route-verifier)
    /// publish to a fanout exchange rather than directly to a queue, so
    /// without this bind messages are published into the void and silently
    /// dropped - declaring the queue alone is not enough to receive them.
    async fn setup_queue(&self, queue_name: &str, exchange_name: &str) -> anyhow::Result<(Channel, Consumer)> {
        let channel = self.connection.create_channel().await?;

        channel
            .exchange_declare(
                exchange_name.into(),
                ExchangeKind::Fanout,
                ExchangeDeclareOptions {
                    durable: true,
                    ..Default::default()
                },
                FieldTable::default(),
            )
            .await?;

        channel
            .queue_declare(
                queue_name.into(),
                QueueDeclareOptions {
                    durable: true,
                    ..Default::default()
                },
                FieldTable::default(),
            )
            .await?;

        channel
            .queue_bind(
                queue_name.into(),
                exchange_name.into(),
                "".into(),
                QueueBindOptions::default(),
                FieldTable::default(),
            )
            .await?;

        let consumer = channel
            .basic_consume(
                queue_name.into(),
                "api".into(),
                BasicConsumeOptions::default(),
                FieldTable::default(),
            )
            .await?;

        Ok((channel, consumer))
    }

    /// Start the domain verification consumer.
    pub async fn start_domain_verification_consumer(
        &self,
        domain_repo: Arc<dyn DomainRepository>,
        mut shutdown: broadcast::Receiver<()>,
    ) -> anyhow::Result<()> {
        let (channel, mut consumer) = self
            .setup_queue(&self.settings.domain_verification_queue, &self.settings.domain_state_exchange)
            .await?;

        info!(
            "Started domain verification consumer on queue: {}",
            self.settings.domain_verification_queue
        );

        loop {
            tokio::select! {
                _ = shutdown.recv() => {
                    info!("Shutting down domain verification consumer");
                    break;
                }
                delivery = consumer.next() => {
                    if let Some(Ok(delivery)) = delivery {
                        let data = &delivery.data;

                        match serde_json::from_slice::<DomainVerificationMessage>(data) {
                            Ok(msg) => {
                                info!("Processing domain verification: {:?}", msg);

                                if let Err(e) = apply_domain_status(domain_repo.as_ref(), &msg).await {
                                    error!("Failed to update domain verification: {}", e);
                                    let _ = channel
                                        .basic_nack(
                                            delivery.delivery_tag,
                                            BasicNackOptions { requeue: true, ..Default::default() },
                                        )
                                        .await;
                                    continue;
                                }

                                let _ = channel
                                    .basic_ack(delivery.delivery_tag, BasicAckOptions::default())
                                    .await;
                            }
                            Err(e) => {
                                warn!("Failed to parse domain verification message: {}", e);
                                // Don't requeue invalid messages
                                let _ = channel
                                    .basic_nack(
                                        delivery.delivery_tag,
                                        BasicNackOptions { requeue: false, ..Default::default() },
                                    )
                                    .await;
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Start the route status consumer (Safe Browsing results).
    pub async fn start_route_status_consumer(
        &self,
        routes: Arc<dyn RouteSafetyRepository>,
        mut shutdown: broadcast::Receiver<()>,
    ) -> anyhow::Result<()> {
        let (channel, mut consumer) = self
            .setup_queue(&self.settings.route_status_queue, &self.settings.route_status_exchange)
            .await?;

        info!(
            "Started route status consumer on queue: {}",
            self.settings.route_status_queue
        );

        loop {
            tokio::select! {
                _ = shutdown.recv() => {
                    info!("Shutting down route status consumer");
                    break;
                }
                delivery = consumer.next() => {
                    if let Some(Ok(delivery)) = delivery {
                        let tag = delivery.delivery_tag;
                        let _ = match handle_route_status(routes.as_ref(), &delivery.data).await {
                            Handled::Done => channel.basic_ack(tag, BasicAckOptions::default()).await,
                            Handled::Unreadable => {
                                channel.basic_nack(tag, BasicNackOptions { requeue: false, ..Default::default() }).await
                            }
                            Handled::Retry => {
                                channel.basic_nack(tag, BasicNackOptions { requeue: true, ..Default::default() }).await
                            }
                        };
                    }
                }
            }
        }

        Ok(())
    }

    /// Check connection health.
    pub fn is_connected(&self) -> bool {
        self.connection.status().connected()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::ApiError;
    use crate::domain::traits::{MockDomainRepository, MockRouteSafetyRepository};
    use serde_json::{json, Value};

    const ROUTE: &str = "11111111-1111-1111-1111-111111111111";

    /// What a message makes the API apply.
    async fn applied(message: Value) -> Option<SafetyCheck> {
        let seen = Arc::new(std::sync::Mutex::new(None));
        let mut routes = MockRouteSafetyRepository::new();
        let store = seen.clone();
        routes.expect_apply().returning(move |id, check| {
            assert_eq!(id.to_string(), ROUTE);
            *store.lock().unwrap() = Some(check.clone());
            Ok(())
        });
        let handled = handle_route_status(&routes, &serde_json::to_vec(&message).unwrap()).await;
        assert_eq!(handled, Handled::Done);
        let check = seen.lock().unwrap().take();
        check
    }

    fn findings(of: &[(&str, &str)]) -> Findings {
        of.iter().map(|(url, threat)| Finding { url: url.to_string(), threat: threat.to_string() }).collect()
    }

    #[tokio::test]
    async fn every_finding_of_a_result_is_applied() {
        let check = applied(json!({
            "route_id": ROUTE, "link": "x", "previous_status": "Active", "new_status": "Blocked",
            "blocked_reason": "Safe Browsing: MALWARE", "threat_type": "MALWARE", "threat_url": "https://a",
            "findings": [{ "url": "https://b", "threat": "MALWARE" }, { "url": "https://a", "threat": "MALWARE" }],
            "checked_at": 1709913600000_i64, "next_check_at": null,
        }))
        .await
        .unwrap();
        assert_eq!(check.checked_at.timestamp_millis(), 1709913600000);
        let expected = findings(&[("https://a", "MALWARE"), ("https://b", "MALWARE")]);
        let reason = "Safe Browsing: MALWARE".to_string();
        assert_eq!(check.verdict, SafetyVerdict::Unsafe { reason, findings: expected, complete: true });
    }

    #[tokio::test]
    async fn an_older_verifier_names_one_threat_or_none() {
        let named = json!({
            "route_id": ROUTE, "new_status": "Blocked", "blocked_reason": "Safe Browsing: MALWARE",
            "threat_type": "MALWARE", "threat_url": "https://a", "checked_at": 1709913600000_i64,
        });
        let one = findings(&[("https://a", "MALWARE")]);
        let reason = "Safe Browsing: MALWARE".to_string();
        assert_eq!(
            applied(named).await.unwrap().verdict,
            SafetyVerdict::Unsafe { reason, findings: one, complete: false }
        );
        assert_eq!(
            applied(json!({ "route_id": ROUTE, "new_status": "Blocked" })).await.unwrap().verdict,
            SafetyVerdict::Unsafe { reason: "Safe Browsing".into(), findings: findings(&[]), complete: false }
        );
    }

    #[tokio::test]
    async fn passes_are_applied_and_unknown_statuses_are_not() {
        let safe = json!({ "route_id": ROUTE, "new_status": "Safe", "findings": [] });
        assert_eq!(applied(safe).await.unwrap().verdict, SafetyVerdict::Safe);
        assert_eq!(applied(json!({ "route_id": ROUTE, "new_status": "Active" })).await, None);
        assert_eq!(applied(json!({ "route_id": "not-a-uuid", "new_status": "Safe" })).await, None);
    }

    #[tokio::test]
    async fn only_a_failure_to_store_is_retried() {
        let mut routes = MockRouteSafetyRepository::new();
        routes.expect_apply().returning(|_, _| Err(ApiError::internal("down")));
        let message = serde_json::to_vec(&json!({ "route_id": ROUTE, "new_status": "Safe" })).unwrap();
        assert_eq!(handle_route_status(&routes, &message).await, Handled::Retry);
        assert_eq!(handle_route_status(&routes, b"not json").await, Handled::Unreadable);
    }

    /// Messages as domain-verifier sends them, and without the next check.
    #[tokio::test]
    async fn domain_status_is_stored_with_the_next_check() {
        let sent = json!({
            "domain_id": ROUTE, "domain_name": "go.example.com", "owner_id": "u", "status": "failed",
            "verification_reason": "txt_record_missing", "last_check_at": 1700000000000_i64, "next_check_at": 1700000300000_i64,
        });
        let (mut null, mut absent) = (sent.clone(), sent.clone());
        null["next_check_at"] = Value::Null;
        absent.as_object_mut().unwrap().remove("next_check_at");
        for (message, expected) in [(sent, Some(1700000300000)), (null, None), (absent, None)] {
            let mut domains = MockDomainRepository::new();
            domains
                .expect_update_verification_status()
                .withf(move |id, status, reason, next| {
                    id.to_string() == ROUTE
                        && (status, reason) == ("Failed", "txt_record_missing")
                        && next.map(|t| t.timestamp_millis()) == expected
                })
                .times(1)
                .returning(|_, _, _, _| Ok(()));
            apply_domain_status(&domains, &serde_json::from_value(message).unwrap()).await.unwrap();
        }
    }
}
