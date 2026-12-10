//! SMTP email sender: a mail provider when credentials are set, otherwise a
//! local relay without TLS or login (MailHog in dev).

use async_trait::async_trait;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use super::sender::EmailSender;
use crate::settings::EmailSettings;

/// SMTPS: TLS from the first byte. Every other port upgrades with STARTTLS.
const IMPLICIT_TLS_PORT: u16 = 465;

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
    async fn send(&self, to: &str, subject: &str, html_body: &str) -> anyhow::Result<()> {
        let email = Message::builder()
            .from(self.from_address.parse()?)
            .to(to.parse()?)
            .subject(subject)
            .header(ContentType::TEXT_HTML)
            .body(html_body.to_string())?;

        self.transport.send(email).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    /// Accepts one connection, offers `extensions` after EHLO, and returns
    /// the commands the client sent.
    async fn fake_server(extensions: &'static [&'static str]) -> (u16, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let commands = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (read, mut write) = stream.into_split();
            let mut lines = BufReader::new(read).lines();
            let mut commands = Vec::new();
            let mut in_data = false;
            write.write_all(b"220 fake ESMTP\r\n").await.unwrap();
            while let Ok(Some(line)) = lines.next_line().await {
                if in_data {
                    if line == "." {
                        in_data = false;
                        write.write_all(b"250 OK\r\n").await.unwrap();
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
            commands
        });
        (port, commands)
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
        let (port, commands) = fake_server(&[]).await;
        let sender = SmtpEmailSender::new(&settings(port, "", "")).unwrap();

        sender
            .send("to@example.com", "Hi", "<p>Hi</p>")
            .await
            .unwrap();
        drop(sender);

        let commands = commands.await.unwrap();
        assert!(commands.contains(&"DATA".to_string()));
        assert!(!commands.contains(&"STARTTLS".to_string()));
        assert!(!commands.contains(&"AUTH".to_string()));
    }

    #[tokio::test]
    async fn starts_tls_before_login_when_credentials_are_set() {
        let (port, commands) = fake_server(&["STARTTLS", "AUTH PLAIN LOGIN"]).await;
        let sender = SmtpEmailSender::new(&settings(port, "user", "secret")).unwrap();

        assert!(sender
            .send("to@example.com", "Hi", "<p>Hi</p>")
            .await
            .is_err());
        drop(sender);

        let commands = commands.await.unwrap();
        assert!(commands.contains(&"STARTTLS".to_string()));
        assert!(!commands.contains(&"AUTH".to_string()));
    }

    #[tokio::test]
    async fn never_logs_in_to_a_server_without_tls() {
        let (port, commands) = fake_server(&["AUTH PLAIN LOGIN"]).await;
        let sender = SmtpEmailSender::new(&settings(port, "user", "secret")).unwrap();

        assert!(sender
            .send("to@example.com", "Hi", "<p>Hi</p>")
            .await
            .is_err());
        drop(sender);

        let commands = commands.await.unwrap();
        assert!(!commands.contains(&"AUTH".to_string()));
        assert!(!commands.contains(&"MAIL".to_string()));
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
