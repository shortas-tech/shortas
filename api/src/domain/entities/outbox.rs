//! Outbox message entity for transactional messaging.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::notification_event::{NotificationEvent, NotificationRecipient};

/// Outbox message status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutboxStatus {
    Pending,
    Processing,
    Completed,
    Failed,
}

impl OutboxStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            OutboxStatus::Pending => "Pending",
            OutboxStatus::Processing => "Processing",
            OutboxStatus::Completed => "Completed",
            OutboxStatus::Failed => "Failed",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "Processing" => OutboxStatus::Processing,
            "Completed" => OutboxStatus::Completed,
            "Failed" => OutboxStatus::Failed,
            _ => OutboxStatus::Pending,
        }
    }
}

/// Outbox message types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutboxMessageType {
    /// Index route in Elasticsearch.
    IndexRoute,
    /// Remove route from Elasticsearch.
    DeleteRouteIndex,
    /// Verify domain DNS.
    VerifyDomain,
    /// Check route against Safe Browsing.
    CheckRouteSafety,
    /// Remove a deleted route from ongoing Safe Browsing verification.
    DeleteRouteSafetyCheck,
    /// Publish a notification event to RabbitMQ for the notification-worker
    /// to render (from its S3 template set) and deliver.
    PublishNotificationEvent,
    /// Send a conversion's current definition to Click Router API.
    PropagateConversion,
    /// Remove a deleted domain from domain-verifier's ongoing checks.
    RemoveDomainVerification,
    /// Recompute which of an owner's resources their plan suspends.
    ReconcileEntitlements,
    /// Re-send every route on a domain whose plan suspension changed.
    SyncDomainRoutes,
    /// Re-send one route whose own plan suspension changed.
    SyncRoute,
    /// Re-send every main route of the workspaces a user owns, after a system
    /// admin blocked or unblocked them.
    ReconcileOwnerBlock,
}

impl OutboxMessageType {
    pub fn as_str(&self) -> &'static str {
        match self {
            OutboxMessageType::IndexRoute => "IndexRoute",
            OutboxMessageType::DeleteRouteIndex => "DeleteRouteIndex",
            OutboxMessageType::VerifyDomain => "VerifyDomain",
            OutboxMessageType::CheckRouteSafety => "CheckRouteSafety",
            OutboxMessageType::DeleteRouteSafetyCheck => "DeleteRouteSafetyCheck",
            OutboxMessageType::PublishNotificationEvent => "PublishNotificationEvent",
            OutboxMessageType::PropagateConversion => "PropagateConversion",
            OutboxMessageType::RemoveDomainVerification => "RemoveDomainVerification",
            OutboxMessageType::ReconcileEntitlements => "ReconcileEntitlements",
            OutboxMessageType::SyncDomainRoutes => "SyncDomainRoutes",
            OutboxMessageType::SyncRoute => "SyncRoute",
            OutboxMessageType::ReconcileOwnerBlock => "ReconcileOwnerBlock",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "IndexRoute" => Some(OutboxMessageType::IndexRoute),
            "DeleteRouteIndex" => Some(OutboxMessageType::DeleteRouteIndex),
            "VerifyDomain" => Some(OutboxMessageType::VerifyDomain),
            "RemoveDomainVerification" => Some(OutboxMessageType::RemoveDomainVerification),
            "CheckRouteSafety" => Some(OutboxMessageType::CheckRouteSafety),
            "DeleteRouteSafetyCheck" => Some(OutboxMessageType::DeleteRouteSafetyCheck),
            "PublishNotificationEvent" => Some(OutboxMessageType::PublishNotificationEvent),
            "PropagateConversion" => Some(OutboxMessageType::PropagateConversion),
            "ReconcileEntitlements" => Some(OutboxMessageType::ReconcileEntitlements),
            "SyncDomainRoutes" => Some(OutboxMessageType::SyncDomainRoutes),
            "SyncRoute" => Some(OutboxMessageType::SyncRoute),
            "ReconcileOwnerBlock" => Some(OutboxMessageType::ReconcileOwnerBlock),
            _ => None,
        }
    }
}

/// Exponential backoff of up to about five minutes.
pub fn retry_delay_seconds(retry_count: i32) -> i64 {
    2_i64.pow(retry_count.clamp(0, 8) as u32)
}

/// Outbox message entity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboxMessage {
    pub id: Uuid,
    pub message_type: OutboxMessageType,
    pub payload: serde_json::Value,
    pub status: OutboxStatus,
    pub retry_count: i32,
    pub max_retries: i32,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub processed_at: Option<DateTime<Utc>>,
    pub next_retry_at: Option<DateTime<Utc>>,
}

impl OutboxMessage {
    /// Create a new outbox message.
    pub fn new(message_type: OutboxMessageType, payload: serde_json::Value) -> Self {
        Self {
            id: Uuid::new_v4(),
            message_type,
            payload,
            status: OutboxStatus::Pending,
            retry_count: 0,
            max_retries: 3,
            error_message: None,
            created_at: Utc::now(),
            processed_at: None,
            next_retry_at: None,
        }
    }

    /// Create a message to index a route. Retried until done, so an outage of
    /// the search service leaves no change out.
    pub fn index_route(route_id: Uuid) -> Self {
        let mut message = Self::new(
            OutboxMessageType::IndexRoute,
            serde_json::json!({ "route_id": route_id }),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to delete a route index. Retried until done.
    pub fn delete_route_index(route_id: Uuid) -> Self {
        let mut message = Self::new(
            OutboxMessageType::DeleteRouteIndex,
            serde_json::json!({ "route_id": route_id }),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to verify a domain.
    pub fn verify_domain(domain_id: Uuid) -> Self {
        Self::new(
            OutboxMessageType::VerifyDomain,
            serde_json::json!({ "domain_id": domain_id }),
        )
    }

    /// Like `verify_domain`, retried until delivered.
    pub fn verify_shared_domain(domain_id: Uuid) -> Self {
        let mut message = Self::verify_domain(domain_id);
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to register a route's current destinations for safety
    /// checks. Retried until delivered, so an outage leaves no route unchecked.
    pub fn check_route_safety(route_id: Uuid) -> Self {
        let mut message = Self::new(
            OutboxMessageType::CheckRouteSafety,
            serde_json::json!({ "route_id": route_id }),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to remove a deleted domain from domain-verifier.
    /// Retried until delivered, so a domain-verifier outage cannot leave the
    /// domain being checked (and blocking its re-registration) for good.
    pub fn remove_domain_verification(domain_id: Uuid) -> Self {
        let mut message = Self::new(
            OutboxMessageType::RemoveDomainVerification,
            serde_json::json!({ "domain_id": domain_id }),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to remove a deleted route from ongoing safety
    /// verification. Retried until delivered.
    pub fn delete_route_safety_check(route_id: Uuid) -> Self {
        let mut message = Self::new(
            OutboxMessageType::DeleteRouteSafetyCheck,
            serde_json::json!({ "route_id": route_id }),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to propagate a conversion. Retried until delivered.
    pub fn propagate_conversion(
        workspace_id: Uuid,
        conversion_id: Uuid,
        public_key: &str,
    ) -> Self {
        let mut message = Self::new(
            OutboxMessageType::PropagateConversion,
            serde_json::json!({
                "workspace_id": workspace_id,
                "conversion_id": conversion_id,
                "public_key": public_key,
            }),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to reconcile an owner's plan suspensions. Retried until done.
    pub fn reconcile_entitlements(owner_id: &str) -> Self {
        let mut message = Self::new(
            OutboxMessageType::ReconcileEntitlements,
            serde_json::json!({ "owner_id": owner_id }),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to re-send a domain's routes. Retried until delivered.
    pub fn sync_domain_routes(domain_id: Uuid) -> Self {
        let mut message = Self::new(
            OutboxMessageType::SyncDomainRoutes,
            serde_json::json!({ "domain_id": domain_id }),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to re-send one route. Retried until delivered.
    pub fn sync_route(route_id: Uuid) -> Self {
        let mut message = Self::new(
            OutboxMessageType::SyncRoute,
            serde_json::json!({ "route_id": route_id }),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to re-send the routes of every workspace `user_id`
    /// owns, after their block changed. Retried until delivered.
    pub fn reconcile_owner_block(user_id: &str) -> Self {
        let mut message = Self::new(
            OutboxMessageType::ReconcileOwnerBlock,
            serde_json::json!({ "user_id": user_id }),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Create a message to publish a notification event. `idempotency_key`
    /// is set to this outbox message's own id if not already set on `event`.
    /// Retried until delivered, so a RabbitMQ outage loses no email.
    pub fn publish_notification_event(event: NotificationEvent) -> Self {
        let mut message = Self::new(
            OutboxMessageType::PublishNotificationEvent,
            serde_json::to_value(&event).expect("NotificationEvent always serializes"),
        );
        message.max_retries = i32::MAX;
        message
    }

    /// Convenience constructor: builds the `NotificationEvent` for you,
    /// stamping its `idempotency_key` with a fresh id shared with this
    /// outbox message.
    pub fn notify(
        notification_id: impl Into<String>,
        recipient: NotificationRecipient,
        context: serde_json::Value,
    ) -> Self {
        let id = Uuid::new_v4();
        let event = NotificationEvent::new(notification_id, recipient, context, id);
        let mut msg = Self::publish_notification_event(event);
        msg.id = id;
        msg
    }

    /// Mark the message as processing.
    pub fn mark_processing(&mut self) {
        self.status = OutboxStatus::Processing;
    }

    /// Mark the message as completed.
    pub fn mark_completed(&mut self) {
        self.status = OutboxStatus::Completed;
        self.processed_at = Some(Utc::now());
    }

    /// Mark the message as failed with retry.
    pub fn mark_failed(&mut self, error: String) {
        self.retry_count += 1;
        self.error_message = Some(error);

        if self.retry_count >= self.max_retries {
            self.status = OutboxStatus::Failed;
        } else {
            self.status = OutboxStatus::Pending;
            // Exponential backoff: 2^retry_count seconds
            let delay = chrono::Duration::seconds(retry_delay_seconds(self.retry_count));
            self.next_retry_at = Some(Utc::now() + delay);
        }
    }

    /// Check if message can be retried.
    pub fn can_retry(&self) -> bool {
        self.retry_count < self.max_retries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_remove_domain_verification_message() {
        let id = Uuid::new_v4();
        let m = OutboxMessage::remove_domain_verification(id);
        assert_eq!(m.message_type, OutboxMessageType::RemoveDomainVerification);
        assert_eq!(m.payload["domain_id"], id.to_string());
        assert_eq!(m.max_retries, i32::MAX);
        // Stored as text in outbox_messages.message_type.
        assert_eq!(
            OutboxMessageType::from_str(m.message_type.as_str()),
            Some(OutboxMessageType::RemoveDomainVerification)
        );
    }

    #[test]
    fn route_messages_are_retried_until_delivered() {
        let id = Uuid::new_v4();
        for message in [
            OutboxMessage::index_route(id),
            OutboxMessage::delete_route_index(id),
            OutboxMessage::check_route_safety(id),
            OutboxMessage::delete_route_safety_check(id),
        ] {
            assert_eq!(message.payload["route_id"], id.to_string());
            assert_eq!(message.max_retries, i32::MAX);
        }
    }

    #[test]
    fn test_outbox_message_creation() {
        let msg = OutboxMessage::index_route(Uuid::new_v4());
        assert!(matches!(msg.message_type, OutboxMessageType::IndexRoute));
        assert!(matches!(msg.status, OutboxStatus::Pending));
        assert_eq!(msg.retry_count, 0);
    }

    #[test]
    fn test_outbox_message_retry() {
        let mut msg = OutboxMessage::verify_domain(Uuid::new_v4());

        msg.mark_failed("Error 1".to_string());
        assert!(msg.can_retry());
        assert_eq!(msg.retry_count, 1);

        msg.mark_failed("Error 2".to_string());
        msg.mark_failed("Error 3".to_string());
        assert!(!msg.can_retry());
        assert!(matches!(msg.status, OutboxStatus::Failed));
    }

    #[test]
    fn test_notify_shares_id_with_idempotency_key() {
        let msg = OutboxMessage::notify(
            "workspace.invite_created",
            NotificationRecipient { user_id: None, email: Some("a@b.com".to_string()) },
            serde_json::json!({}),
        );

        assert!(matches!(msg.message_type, OutboxMessageType::PublishNotificationEvent));
        assert_eq!(msg.payload["notification_id"], "workspace.invite_created");
        assert_eq!(msg.payload["idempotency_key"], msg.id.to_string());
    }

    #[test]
    fn plan_messages_round_trip_and_retry_until_done() {
        let owner = OutboxMessage::reconcile_entitlements("user-1");
        let domain_id = Uuid::new_v4();
        let domain = OutboxMessage::sync_domain_routes(domain_id);
        let route_id = Uuid::new_v4();
        let route = OutboxMessage::sync_route(route_id);
        let owner_block = OutboxMessage::reconcile_owner_block("user-2");
        for (message, kind) in [
            (&owner, OutboxMessageType::ReconcileEntitlements),
            (&domain, OutboxMessageType::SyncDomainRoutes),
            (&route, OutboxMessageType::SyncRoute),
            (&owner_block, OutboxMessageType::ReconcileOwnerBlock),
        ] {
            assert_eq!(message.message_type, kind);
            assert_eq!(OutboxMessageType::from_str(kind.as_str()), Some(kind));
            assert_eq!(message.max_retries, i32::MAX);
        }
        assert_eq!(owner.payload["owner_id"], "user-1");
        assert_eq!(domain.payload["domain_id"], domain_id.to_string());
        assert_eq!(route.payload["route_id"], route_id.to_string());
        assert_eq!(owner_block.payload["user_id"], "user-2");
    }
}
