//! SMTP email sender: a mail provider when credentials are set, otherwise a
//! local relay without TLS or login (MailHog in dev).

use async_trait::async_trait;
use lettre::message::header::{ContentType, HeaderName, HeaderValue};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use super::sender::{EmailMessage, EmailSender};
use crate::settings::EmailSettings;

/// SMTPS: TLS from the first byte. Every other port upgrades with STARTTLS.
const IMPLICIT_TLS_PORT: u16 = 465;

/// Resend drops an email whose key it has already seen in the last 24 hours.
/// Other providers ignore the header.
const IDEMPOTENCY_HEADER: HeaderName = HeaderName::new_from_ascii_str("Resend-Idempotency-Key");

pub struct SmtpEmailSender {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from_address: String,
}

impl SmtpEmailSender {
    pub fn new(settings: &EmailSettings) -> anyhow::Result<Self> {
        let host = &settings.smtp_host;
        let builder = match (
            settings.smtp_username.as_str(),
            settings.smtp_password.as_str(),
        ) {
            ("", "") => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host),
            ("", _) | (_, "") => {
                anyhow::bail!("email.smtp_username and email.smtp_password must be set together")
            }
            // Both variants require TLS, so credentials never go out in the clear.
            (username, password) => {
                let relay = if settings.smtp_port == IMPLICIT_TLS_PORT {
                    AsyncSmtpTransport::<Tokio1Executor>::relay(host)?
                } else {
                    AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)?
                };
                relay.credentials(Credentials::new(username.to_string(), password.to_string()))
            }
        };
        let transport = builder.port(settings.smtp_port).build();

        Ok(Self {
            transport,
            from_address: settings.from_address.clone(),
        })
    }
}

#[async_trait]
impl EmailSender for SmtpEmailSender {
    async fn send(&self, message: &EmailMessage) -> anyhow::Result<()> {
        let email = Message::builder()
            .from(self.from_address.parse()?)
            .to(message.to.parse()?)
            .subject(&message.subject)
            // Without this, the current time is used and a retry would differ.
            .date(message.date.into())
            .raw_header(HeaderValue::new(
                IDEMPOTENCY_HEADER,
                message.idempotency_key.to_string(),
            ))
            .header(ContentType::TEXT_HTML)
            .body(message.html_body.clone())?;

        self.transport.send(email).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;
    use uuid::Uuid;

    /// What the client sent: its commands, and the lines of each message.
    struct Received {
        commands: Vec<String>,
        messages: Vec<Vec<String>>,
    }

    /// Accepts one connection, offers `extensions` after EHLO, and returns
    /// what the client sent.
    async fn fake_server(extensions: &'static [&'static str]) -> (u16, JoinHandle<Received>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (read, mut write) = stream.into_split();
            let mut lines = BufReader::new(read).lines();
            let mut commands = Vec::new();
            let mut messages: Vec<Vec<String>> = Vec::new();
            let mut in_data = false;
            write.write_all(b"220 fake ESMTP\r\n").await.unwrap();
            while let Ok(Some(line)) = lines.next_line().await {
                if in_data {
                    if line == "." {
                        in_data = false;
                        write.write_all(b"250 OK\r\n").await.unwrap();
                    } else {
                        messages.last_mut().unwrap().push(line);
                    }
                    continue;
                }
                let verb = line
                    .split([' ', ':'])
                    .next()
                    .unwrap_or_default()
                    .to_uppercase();
                let reply = match verb.as_str() {
                    "EHLO" => {
                        let mut reply = String::from("250-fake\r\n");
                        for extension in extensions {
                            reply.push_str(&format!("250-{extension}\r\n"));
                        }
                        reply + "250 8BITMIME\r\n"
                    }
                    "DATA" => {
                        in_data = true;
                        messages.push(Vec::new());
                        "354 Go ahead\r\n".to_string()
                    }
                    // Refuse the upgrade: the test has no trusted certificate.
                    "STARTTLS" => "454 TLS not available\r\n".to_string(),
                    "QUIT" => "221 Bye\r\n".to_string(),
                    _ => "250 OK\r\n".to_string(),
                };
                commands.push(verb);
                if write.write_all(reply.as_bytes()).await.is_err() {
                    break;
                }
            }
            Received { commands, messages }
        });
        (port, received)
    }

    fn message() -> EmailMessage {
        EmailMessage {
            to: "to@example.com".to_string(),
            subject: "Hi".to_string(),
            html_body: "<p>Hi</p>".to_string(),
            idempotency_key: Uuid::from_u128(1),
            date: Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap(),
        }
    }

    fn settings(port: u16, username: &str, password: &str) -> EmailSettings {
        EmailSettings {
            provider: "smtp".to_string(),
            smtp_host: "127.0.0.1".to_string(),
            smtp_port: port,
            smtp_username: username.to_string(),
            smtp_password: password.to_string(),
            ..EmailSettings::default()
        }
    }

    #[tokio::test]
    async fn sends_without_tls_or_login_when_credentials_are_empty() {
        let (port, received) = fake_server(&[]).await;
        let sender = SmtpEmailSender::new(&settings(port, "", "")).unwrap();

        sender.send(&message()).await.unwrap();
        drop(sender);

        let commands = received.await.unwrap().commands;
        assert!(commands.contains(&"DATA".to_string()));
        assert!(!commands.contains(&"STARTTLS".to_string()));
        assert!(!commands.contains(&"AUTH".to_string()));
    }

    #[tokio::test]
    async fn starts_tls_before_login_when_credentials_are_set() {
        let (port, received) = fake_server(&["STARTTLS", "AUTH PLAIN LOGIN"]).await;
        let sender = SmtpEmailSender::new(&settings(port, "user", "secret")).unwrap();

        assert!(sender.send(&message()).await.is_err());
        drop(sender);

        let commands = received.await.unwrap().commands;
        assert!(commands.contains(&"STARTTLS".to_string()));
        assert!(!commands.contains(&"AUTH".to_string()));
    }

    #[tokio::test]
    async fn never_logs_in_to_a_server_without_tls() {
        let (port, received) = fake_server(&["AUTH PLAIN LOGIN"]).await;
        let sender = SmtpEmailSender::new(&settings(port, "user", "secret")).unwrap();

        assert!(sender.send(&message()).await.is_err());
        drop(sender);

        let commands = received.await.unwrap().commands;
        assert!(!commands.contains(&"AUTH".to_string()));
        assert!(!commands.contains(&"MAIL".to_string()));
    }

    #[tokio::test]
    async fn sends_the_idempotency_key_and_the_given_date() {
        let (port, received) = fake_server(&[]).await;
        let sender = SmtpEmailSender::new(&settings(port, "", "")).unwrap();

        sender.send(&message()).await.unwrap();
        drop(sender);

        let lines = received.await.unwrap().messages.remove(0);
        for header in [
            "Resend-Idempotency-Key: 00000000-0000-0000-0000-000000000001",
            "Date: Fri, 02 Jan 2026 03:04:05 +0000",
        ] {
            assert!(lines.iter().any(|line| line == header), "{lines:?}");
        }
    }

    #[tokio::test]
    async fn sending_a_message_again_repeats_it_exactly() {
        let mut attempts = Vec::new();
        for _ in 0..2 {
            let (port, received) = fake_server(&[]).await;
            let sender = SmtpEmailSender::new(&settings(port, "", "")).unwrap();
            sender.send(&message()).await.unwrap();
            drop(sender);
            attempts.push(received.await.unwrap().messages);
            // Long enough for a date taken from the clock to change.
            tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
        }

        assert_eq!(attempts[0].len(), 1);
        assert_eq!(attempts[0], attempts[1]);
    }

    #[test]
    fn rejects_half_configured_credentials() {
        assert!(SmtpEmailSender::new(&settings(587, "user", "")).is_err());
        assert!(SmtpEmailSender::new(&settings(587, "", "secret")).is_err());
    }

    #[test]
    fn debug_output_hides_the_password() {
        let output = format!("{:?}", settings(587, "user", "hunter2"));
        assert!(!output.contains("hunter2"));
    }
}
