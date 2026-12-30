//! RabbitMQ consume loop: render + deliver one `NotificationEvent` per
//! message, across whatever channels its template declares.

use std::sync::Arc;

use futures::StreamExt;
use handlebars::Handlebars;
use lapin::{
    options::{BasicAckOptions, BasicConsumeOptions, BasicNackOptions, BasicPublishOptions},
    types::{AMQPValue, FieldTable},
    BasicProperties,
};
use shortas_common::shutdown::CancellationToken;
use tracing::{error, info, warn};

use api::domain::entities::{Notification, NotificationEvent};
use api::domain::traits::{NotificationRepository, UserRepository};
use api::infrastructure::email::{EmailMessage, EmailSender};
use api::infrastructure::messaging::{connect, declare_notification_topology, RECONNECT_DELAY};
use api::infrastructure::storage::{TemplateSet, TemplateStore};
use api::settings::RabbitMqSettings;

pub struct NotificationWorker {
    settings: RabbitMqSettings,
    notification_repo: Arc<dyn NotificationRepository>,
    user_repo: Arc<dyn UserRepository>,
    email_sender: Arc<dyn EmailSender>,
    template_store: Arc<TemplateStore>,
}

impl NotificationWorker {
    pub fn new(
        settings: RabbitMqSettings,
        notification_repo: Arc<dyn NotificationRepository>,
        user_repo: Arc<dyn UserRepository>,
        email_sender: Arc<dyn EmailSender>,
        template_store: Arc<TemplateStore>,
    ) -> Self {
        Self {
            settings,
            notification_repo,
            user_repo,
            email_sender,
            template_store,
        }
    }

    /// Consumes notifications until `stop` is cancelled, connecting again
    /// whenever the connection is lost.
    pub async fn run(&self, stop: &CancellationToken) {
        while !stop.is_cancelled() {
            if let Err(e) = self.consume(stop).await {
                warn!("Consumer stopped, reconnecting: {:#}", e);
                stop.run_until_cancelled(tokio::time::sleep(RECONNECT_DELAY)).await;
            }
        }
    }

    async fn open(&self) -> anyhow::Result<(lapin::Connection, lapin::Channel, lapin::Consumer)> {
        let connection = connect(&self.settings).await?;
        let channel = connection.create_channel().await?;

        declare_notification_topology(&channel, &self.settings).await?;

        let consumer = channel
            .basic_consume(
                self.settings.notifications_queue.as_str().into(),
                "notification-worker".into(),
                BasicConsumeOptions::default(),
                FieldTable::default(),
            )
            .await?;
        Ok((connection, channel, consumer))
    }

    /// Consumes over one connection. Returns an error when that is lost, and
    /// `Ok` once `stop` is cancelled and the message being handled is confirmed.
    async fn consume(&self, stop: &CancellationToken) -> anyhow::Result<()> {
        let Some(opened) = stop.run_until_cancelled(self.open()).await else { return Ok(()) };
        let (connection, channel, mut consumer) = opened?;

        info!(
            "notification-worker consuming queue '{}'",
            self.settings.notifications_queue
        );

        while let Some(next) = stop.run_until_cancelled(consumer.next()).await {
            let delivery = next.ok_or_else(|| anyhow::anyhow!("the consumer was closed"))??;

            match serde_json::from_slice::<NotificationEvent>(&delivery.data) {
                Ok(event) => {
                    if let Err(e) = self.handle_event(&event).await {
                        warn!("Failed to process notification '{}': {}", event.notification_id, e);
                        let retries = retry_count(&delivery, &self.settings.notifications_queue);
                        if retries >= self.settings.notifications_max_retries {
                            error!(
                                "Giving up on notification '{}' ({}) after {} retries",
                                event.notification_id, event.idempotency_key, retries
                            );
                            self.dead_letter(&channel, &delivery.data).await;
                            channel.basic_ack(delivery.delivery_tag, BasicAckOptions::default()).await?;
                            continue;
                        }
                        channel
                            .basic_nack(
                                delivery.delivery_tag,
                                BasicNackOptions { requeue: false, ..Default::default() },
                            )
                            .await?;
                        continue;
                    }
                    channel.basic_ack(delivery.delivery_tag, BasicAckOptions::default()).await?;
                }
                Err(e) => {
                    warn!("Failed to parse notification event, dead-lettering: {}", e);
                    self.dead_letter(&channel, &delivery.data).await;
                    channel.basic_ack(delivery.delivery_tag, BasicAckOptions::default()).await?;
                }
            }
        }
        // Sends the confirmations that are still on their way.
        connection.close(200, "stopping".into()).await?;
        Ok(())
    }

    /// Publish a message straight to the dead queue (bypassing the
    /// exchange/retry loop entirely) for manual inspection.
    async fn dead_letter(&self, channel: &lapin::Channel, body: &[u8]) {
        let result = channel
            .basic_publish(
                "".into(),
                self.settings.notifications_dead_queue.as_str().into(),
                BasicPublishOptions::default(),
                body,
                BasicProperties::default().with_delivery_mode(2),
            )
            .await;

        if let Err(e) = result {
            error!("Failed to dead-letter notification message: {}", e);
        }
    }

    async fn handle_event(&self, event: &NotificationEvent) -> anyhow::Result<()> {
        let template_set = self.template_store.get(&event.notification_id).await?;
        template_set.validate_context(&event.context)?;

        for channel in &template_set.metadata.channels {
            match channel.as_str() {
                "in_app" => deliver_in_app(&self.notification_repo, event, &template_set).await?,
                "email" => deliver_email(&self.user_repo, &self.email_sender, event, &template_set).await?,
                other => warn!("Unknown notification channel '{}', skipping", other),
            }
        }

        Ok(())
    }

}

/// Deliver the in-app channel: renders `template_set.in_app` and stores it
/// via `notification_repo`. A free function (rather than a `NotificationWorker`
/// method) so it only depends on the one repository it actually needs, which
/// keeps it unit-testable without a live S3-backed `TemplateStore`.
async fn deliver_in_app(
    notification_repo: &Arc<dyn NotificationRepository>,
    event: &NotificationEvent,
    template_set: &TemplateSet,
) -> anyhow::Result<()> {
    let Some(user_id) = &event.recipient.user_id else {
        info!(
            "Skipping in_app delivery for '{}': recipient has no user_id",
            event.notification_id
        );
        return Ok(());
    };

    let Some(in_app_template) = &template_set.in_app else {
        warn!(
            "Notification '{}' declares in_app channel but has no in_app.hbs",
            event.notification_id
        );
        return Ok(());
    };

    let rendered_text = render(in_app_template, &event.context)?;

    let notification = Notification::with_rendered_text(
        user_id.clone(),
        event.notification_id.clone(),
        event.context.clone(),
        rendered_text,
    );
    notification_repo.create(&notification).await?;

    info!(
        "Created in-app notification '{}' for user {}",
        event.notification_id, user_id
    );
    Ok(())
}

/// Deliver the email channel: resolves the recipient's address (falling back
/// to a `user_repo` lookup), renders `template_set.email_subject`/`email_body`,
/// and sends via `email_sender`. See `deliver_in_app` for why this is a free
/// function rather than a method.
async fn deliver_email(
    user_repo: &Arc<dyn UserRepository>,
    email_sender: &Arc<dyn EmailSender>,
    event: &NotificationEvent,
    template_set: &TemplateSet,
) -> anyhow::Result<()> {
    let to_email = match &event.recipient.email {
        Some(email) => email.clone(),
        None => {
            let user_id = event.recipient.user_id.as_ref().ok_or_else(|| {
                anyhow::anyhow!("Email channel needs recipient.email or recipient.user_id")
            })?;
            user_repo
                .get_by_id(user_id)
                .await?
                .ok_or_else(|| {
                    anyhow::anyhow!("User '{}' not found for email delivery", user_id)
                })?
                .email
        }
    };

    let (Some(subject_template), Some(body_template)) =
        (&template_set.email_subject, &template_set.email_body)
    else {
        warn!(
            "Notification '{}' declares email channel but is missing email.subject.hbs/email.body.hbs",
            event.notification_id
        );
        return Ok(());
    };

    // The key and date come from the event, so every retry sends the same email.
    let message = EmailMessage {
        to: to_email,
        subject: render(subject_template, &event.context)?,
        html_body: render(body_template, &event.context)?,
        idempotency_key: event.idempotency_key,
        date: event.occurred_at,
    };
    email_sender.send(&message).await?;

    info!(
        "Sent email for notification '{}' to {}",
        event.notification_id, message.to
    );
    Ok(())
}

fn render(template: &str, context: &serde_json::Value) -> anyhow::Result<String> {
    let hb = Handlebars::new();
    Ok(hb.render_template(template, context)?.trim().to_string())
}

/// How many times this message was already rejected from `queue`, which is how
/// many retries came before this delivery. RabbitMQ keeps one `x-death` entry
/// per queue and reason and increments its `count`.
fn retry_count(delivery: &lapin::message::Delivery, queue: &str) -> i64 {
    let Some(AMQPValue::FieldArray(deaths)) = delivery
        .properties
        .headers()
        .as_ref()
        .and_then(|h| h.inner().get("x-death"))
    else {
        return 0;
    };
    let is = |value: Option<&AMQPValue>, expected: &str| {
        matches!(value, Some(AMQPValue::LongString(s)) if s.as_bytes() == expected.as_bytes())
    };
    deaths
        .as_slice()
        .iter()
        .find_map(|death| match death {
            AMQPValue::FieldTable(t)
                if is(t.inner().get("queue"), queue) && is(t.inner().get("reason"), "rejected") =>
            {
                match t.inner().get("count") {
                    Some(AMQPValue::LongLongInt(count)) => Some(*count),
                    _ => None,
                }
            }
            _ => None,
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lapin::message::Delivery;
    use lapin::types::{AMQPValue, FieldArray, FieldTable, LongString};
    use std::fs;

    fn fixture_path(name: &str) -> String {
        format!(
            "{}/../notification-templates/workspace.invite_created/{}",
            env!("CARGO_MANIFEST_DIR"),
            name
        )
    }

    fn delivery_with_headers(headers: Option<FieldTable>) -> Delivery {
        let mut properties = BasicProperties::default();
        if let Some(headers) = headers {
            properties = properties.with_headers(headers);
        }
        let mut delivery = Delivery::mock(1, "".into(), "".into(), false, Vec::new());
        delivery.properties = properties;
        delivery
    }

    fn death(queue: &str, reason: &str, count: i64) -> AMQPValue {
        let mut entry = FieldTable::default();
        entry.insert("queue".into(), AMQPValue::LongString(queue.into()));
        entry.insert("reason".into(), AMQPValue::LongString(reason.into()));
        entry.insert("count".into(), AMQPValue::LongLongInt(count));
        AMQPValue::FieldTable(entry)
    }

    fn delivery_with_x_death(x_death: AMQPValue) -> Delivery {
        let mut headers = FieldTable::default();
        headers.insert("x-death".into(), x_death);
        delivery_with_headers(Some(headers))
    }

    #[test]
    fn test_retry_count_is_zero_on_first_delivery() {
        assert_eq!(retry_count(&delivery_with_headers(None), "notifications"), 0);
        let delivery = delivery_with_headers(Some(FieldTable::default()));
        assert_eq!(retry_count(&delivery, "notifications"), 0);
    }

    #[test]
    fn test_retry_count_reads_the_main_queues_rejections() {
        let mut deaths = FieldArray::default();
        deaths.push(death("notifications.retry", "expired", 7));
        deaths.push(death("notifications", "expired", 9));
        deaths.push(death("notifications", "rejected", 4));
        let delivery = delivery_with_x_death(AMQPValue::FieldArray(deaths));
        assert_eq!(retry_count(&delivery, "notifications"), 4);
    }

    #[test]
    fn test_retry_count_ignores_x_death_of_wrong_type() {
        let delivery =
            delivery_with_x_death(AMQPValue::LongString(LongString::from("not-an-array")));
        assert_eq!(retry_count(&delivery, "notifications"), 0);
    }

    #[test]
    fn test_render_substitutes_context_and_trims_whitespace() {
        let rendered = render("  Hello, {{name}}!  ", &serde_json::json!({"name": "Ada"}))
            .expect("render should succeed");
        assert_eq!(rendered, "Hello, Ada!");
    }

    #[test]
    fn test_render_missing_key_renders_empty_placeholder() {
        let rendered =
            render("Hello, {{name}}!", &serde_json::json!({})).expect("render should succeed");
        assert_eq!(rendered, "Hello, !");
    }

    #[test]
    fn test_render_real_invite_created_subject_template() {
        let template = fs::read_to_string(fixture_path("email.subject.hbs"))
            .expect("fixture template should exist");
        let context = serde_json::json!({
            "workspace_name": "Acme",
            "inviter_name": "Jane",
        });
        let rendered = render(&template, &context).expect("render should succeed");
        assert!(!rendered.is_empty());
    }

    fn invite_accepted_path(name: &str) -> String {
        format!(
            "{}/../notification-templates/workspace.invite_accepted/{}",
            env!("CARGO_MANIFEST_DIR"),
            name
        )
    }

    #[test]
    fn test_render_real_invite_accepted_in_app_template() {
        let template = fs::read_to_string(invite_accepted_path("in_app.hbs"))
            .expect("fixture template should exist");
        let context = serde_json::json!({ "workspace_name": "Acme", "invitee_name": "Bob" });
        let rendered = render(&template, &context).expect("render should succeed");
        assert_eq!(rendered.trim(), "Bob joined \"Acme\"");
    }

    #[test]
    fn test_invite_accepted_is_in_app_only() {
        let raw = fs::read_to_string(invite_accepted_path("metadata.json"))
            .expect("fixture metadata should exist");
        let metadata: TemplateMetadata = serde_json::from_str(&raw).expect("metadata should parse");
        assert_eq!(metadata.channels, vec!["in_app".to_string()]);
        assert_eq!(metadata.required_context, vec!["workspace_name", "invitee_name"]);
    }

    // --- deliver_in_app / deliver_email ---

    use api::domain::entities::{NotificationRecipient, User};
    use api::domain::traits::{MockNotificationRepository, MockUserRepository};
    use api::infrastructure::email::MockEmailSender;
    use api::infrastructure::storage::TemplateMetadata;

    fn event(user_id: Option<&str>, email: Option<&str>) -> NotificationEvent {
        NotificationEvent::new(
            "workspace.invite_created",
            NotificationRecipient {
                user_id: user_id.map(String::from),
                email: email.map(String::from),
            },
            serde_json::json!({ "workspace_name": "Acme", "inviter_name": "Jane" }),
            uuid::Uuid::new_v4(),
        )
    }

    fn template_set(in_app: Option<&str>, email_subject: Option<&str>, email_body: Option<&str>) -> TemplateSet {
        TemplateSet {
            metadata: TemplateMetadata {
                channels: vec!["in_app".to_string(), "email".to_string()],
                required_context: vec![],
                description: String::new(),
            },
            email_subject: email_subject.map(String::from),
            email_body: email_body.map(String::from),
            in_app: in_app.map(String::from),
        }
    }

    #[tokio::test]
    async fn test_deliver_in_app_creates_rendered_notification() {
        let mut repo = MockNotificationRepository::new();
        repo.expect_create()
            .withf(|n| n.user_id == "user-1" && n.rendered_text.as_deref() == Some("Jane invited you to Acme"))
            .returning(|n| Ok(n.clone()));
        let repo: Arc<dyn NotificationRepository> = Arc::new(repo);

        let event = event(Some("user-1"), None);
        let templates = template_set(Some("{{inviter_name}} invited you to {{workspace_name}}"), None, None);

        deliver_in_app(&repo, &event, &templates).await.unwrap();
    }

    #[tokio::test]
    async fn test_deliver_in_app_skips_when_no_user_id() {
        let mut repo = MockNotificationRepository::new();
        repo.expect_create().times(0);
        let repo: Arc<dyn NotificationRepository> = Arc::new(repo);

        let event = event(None, Some("someone@example.com"));
        let templates = template_set(Some("hello"), None, None);

        deliver_in_app(&repo, &event, &templates).await.unwrap();
    }

    #[tokio::test]
    async fn test_deliver_in_app_skips_when_no_in_app_template() {
        let mut repo = MockNotificationRepository::new();
        repo.expect_create().times(0);
        let repo: Arc<dyn NotificationRepository> = Arc::new(repo);

        let event = event(Some("user-1"), None);
        let templates = template_set(None, None, None);

        deliver_in_app(&repo, &event, &templates).await.unwrap();
    }

    #[tokio::test]
    async fn test_deliver_email_uses_explicit_recipient_email() {
        let user_repo: Arc<dyn UserRepository> = Arc::new(MockUserRepository::new());

        let mut sender = MockEmailSender::new();
        sender
            .expect_send()
            .withf(|m| m.to == "explicit@example.com" && m.subject == "Jane invited you to join \"Acme\" on Shortas")
            .returning(|_| Ok(()));
        let sender: Arc<dyn EmailSender> = Arc::new(sender);

        let event = event(None, Some("explicit@example.com"));
        let templates = template_set(
            None,
            Some("{{inviter_name}} invited you to join \"{{workspace_name}}\" on Shortas"),
            Some("Click here"),
        );

        deliver_email(&user_repo, &sender, &event, &templates).await.unwrap();
    }

    #[tokio::test]
    async fn test_deliver_email_falls_back_to_user_repo_lookup() {
        let mut user_repo = MockUserRepository::new();
        user_repo.expect_get_by_id().returning(|id| {
            Ok(Some(User {
                id: id.to_string(),
                email: "looked-up@example.com".to_string(),
                name: None,
                created_at: chrono::Utc::now(),
                updated_at: chrono::Utc::now(),
                blocked_at: None,
                is_admin: false,
            }))
        });
        let user_repo: Arc<dyn UserRepository> = Arc::new(user_repo);

        let mut sender = MockEmailSender::new();
        sender
            .expect_send()
            .withf(|m| m.to == "looked-up@example.com")
            .returning(|_| Ok(()));
        let sender: Arc<dyn EmailSender> = Arc::new(sender);

        let event = event(Some("user-1"), None);
        let templates = template_set(None, Some("subject"), Some("body"));

        deliver_email(&user_repo, &sender, &event, &templates).await.unwrap();
    }

    #[tokio::test]
    async fn test_deliver_email_repeats_the_same_message_for_the_same_event() {
        let user_repo: Arc<dyn UserRepository> = Arc::new(MockUserRepository::new());
        let sent = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut sender = MockEmailSender::new();
        sender.expect_send().returning({
            let sent = sent.clone();
            move |m| {
                sent.lock().unwrap().push(m.clone());
                Ok(())
            }
        });
        let sender: Arc<dyn EmailSender> = Arc::new(sender);
        let templates = template_set(None, Some("subject"), Some("body"));

        let first = event(None, Some("someone@example.com"));
        let second = event(None, Some("someone@example.com"));
        for event in [&first, &first, &second] {
            deliver_email(&user_repo, &sender, event, &templates).await.unwrap();
        }

        let sent = sent.lock().unwrap();
        assert_eq!(sent[0].idempotency_key, first.idempotency_key);
        assert_eq!(sent[0].date, first.occurred_at);
        assert_eq!(sent[0], sent[1]);
        assert_ne!(sent[0].idempotency_key, sent[2].idempotency_key);
    }

    #[tokio::test]
    async fn test_deliver_email_errors_when_user_not_found() {
        let mut user_repo = MockUserRepository::new();
        user_repo.expect_get_by_id().returning(|_| Ok(None));
        let user_repo: Arc<dyn UserRepository> = Arc::new(user_repo);
        let sender: Arc<dyn EmailSender> = Arc::new(MockEmailSender::new());

        let event = event(Some("user-1"), None);
        let templates = template_set(None, Some("subject"), Some("body"));

        let err = deliver_email(&user_repo, &sender, &event, &templates).await.unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    #[tokio::test]
    async fn test_deliver_email_skips_when_templates_missing() {
        let user_repo: Arc<dyn UserRepository> = Arc::new(MockUserRepository::new());

        let mut sender = MockEmailSender::new();
        sender.expect_send().times(0);
        let sender: Arc<dyn EmailSender> = Arc::new(sender);

        let event = event(None, Some("explicit@example.com"));
        let templates = template_set(None, None, None); // no subject/body templates

        deliver_email(&user_repo, &sender, &event, &templates).await.unwrap();
    }

    /// Needs `TEST_RABBITMQ_ADDRESS`, such as `localhost:5672`, with the
    /// default guest account.
    #[tokio::test]
    #[ignore = "needs RabbitMQ"]
    async fn a_rejected_notification_comes_back_later_and_its_retries_are_counted() {
        let id = uuid::Uuid::new_v4().simple().to_string();
        let settings = RabbitMqSettings {
            url: format!("amqp://guest:guest@{}/%2f", std::env::var("TEST_RABBITMQ_ADDRESS").unwrap()),
            notifications_exchange: format!("n-{id}"),
            notifications_queue: format!("n-{id}"),
            notifications_retry_queue: format!("r-{id}"),
            notifications_dead_queue: format!("d-{id}"),
            notifications_retry_delay_ms: 500,
            ..Default::default()
        };
        let connection = connect(&settings).await.unwrap();
        let channel = connection.create_channel().await.unwrap();
        // Twice, as the API and this worker do.
        declare_notification_topology(&channel, &settings).await.unwrap();
        declare_notification_topology(&channel, &settings).await.unwrap();
        let queue = settings.notifications_queue.as_str();
        let (options, arguments) = (BasicConsumeOptions::default(), FieldTable::default());
        let mut consumer = channel.basic_consume(queue.into(), "test".into(), options, arguments).await.unwrap();
        let (exchange, options) = (settings.notifications_exchange.as_str(), BasicPublishOptions::default());
        channel.basic_publish(exchange.into(), "a.b".into(), options, b"{}", Default::default()).await.unwrap();

        for retries in 0..=3 {
            let sent = std::time::Instant::now();
            let next = tokio::time::timeout(std::time::Duration::from_secs(5), consumer.next()).await;
            let delivery = next.expect("the notification was lost").unwrap().unwrap();
            assert_eq!(retry_count(&delivery, queue), retries);
            assert!(retries == 0 || sent.elapsed().as_millis() >= 400, "came back after {:?}", sent.elapsed());
            let reject = BasicNackOptions { requeue: false, ..Default::default() };
            channel.basic_nack(delivery.delivery_tag, reject).await.unwrap();
        }
        for queue in [&settings.notifications_queue, &settings.notifications_retry_queue, &settings.notifications_dead_queue] {
            channel.queue_delete(queue.as_str().into(), Default::default()).await.unwrap();
        }
        for exchange in [settings.notifications_exchange.clone(), format!("{}.retry", settings.notifications_exchange)] {
            channel.exchange_delete(exchange.into(), Default::default()).await.unwrap();
        }
    }
}
