use std::net::IpAddr;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use redis::Client;
use redis::Script;
use tokio::time::timeout;
use tracing::info;

use crate::core::session::{Session, SessionDetector};

use super::settings::Redis;

const EXPIRATION_OFFSET: i64 = 30 * 60;
const REDIS_TIMEOUT_SECS: u64 = 5;  // 5 second timeout for Redis operations

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_RETRIES: usize = 5;
const MAX_RETRY_DELAY: Duration = Duration::from_secs(1);

const LUA_SCRIPT: &str = r#"
    local current = redis.call('GET', KEYS[1]) or 'none'
    local expiry = tonumber(ARGV[2])

    if current == 'none' then
        local json = cjson.decode('{}')

        json['first'] = tonumber(ARGV[1])
        json['last'] = tonumber(ARGV[1])
        json['count'] = 1

        local json_str = cjson.encode(json)
        redis.call('SET', KEYS[1], json_str)
        redis.call('EXPIRE', KEYS[1], expiry)

        return json_str
    else
        local json = cjson.decode(current)

        json['last'] = tonumber(ARGV[1])
        json['count'] = json['count'] + 1

        local json_str = cjson.encode(json)
        redis.call('SET', KEYS[1], json_str)
        redis.call('EXPIRE', KEYS[1], expiry)

        return json_str
    end
"#;

#[derive(Clone)]
pub struct RedisSessionDetector {
    connection_manager: ConnectionManager,
    script: Script,
}

impl RedisSessionDetector {
    /// Connects to `redis://`, or to `rediss://` for TLS. A server whose
    /// certificate is not trusted is refused.
    pub async fn new(settings: &Redis) -> Result<Self> {
        // Without the password, which the address may contain.
        let client = Client::open(settings.host.as_str()).context("the Redis address is invalid")?;
        let address = client.get_connection_info().addr().to_string();
        info!("  redis -> connecting to {address}");

        // Reconnects by itself once connected. The first connection must
        // fail soon, or a wrong address or certificate would go unnoticed for
        // minutes.
        let config = ConnectionManagerConfig::new()
            .set_connection_timeout(Some(CONNECT_TIMEOUT))
            // `detect` has its own, longer limit.
            .set_response_timeout(None)
            .set_number_of_retries(CONNECT_RETRIES)
            .set_max_delay(MAX_RETRY_DELAY);
        let connection_manager = ConnectionManager::new_with_config(client, config)
            .await
            .with_context(|| format!("connecting to Redis at {address} failed"))?;

        info!("  redis -> Connection manager established successfully");

        // Pre-compile the Lua script once at initialization
        let script = Script::new(LUA_SCRIPT);

        Ok(Self {
            connection_manager,
            script,
        })
    }
}

#[async_trait::async_trait]
impl SessionDetector for RedisSessionDetector {
    async fn detect(
        &self,
        route_id: &str,
        ip_addr: &IpAddr,
        click_time: &DateTime<Utc>,
    ) -> Result<Session> {
        let click_timestamp = click_time.timestamp_millis();

        let root_key = format!("sessions:{}:{}", route_id, ip_addr);

        // Clone the connection manager (lightweight, uses Arc internally)
        let mut connection = self.connection_manager.clone();

        // Use the pre-compiled script to avoid compilation overhead on every call
        let result = timeout(
            Duration::from_secs(REDIS_TIMEOUT_SECS),
            self.script
                .key(root_key)
                .arg(click_timestamp)
                .arg(EXPIRATION_OFFSET)
                .invoke_async::<String>(&mut connection),
        )
        .await
        .context("Redis session lookup timed out")?
        .context("Redis session lookup failed")?;

        let session: Session = serde_json::from_str(&result)?;

        Ok(session)
    }
}

/// Against the Redis of `make aws-up`, which speaks only TLS.
#[cfg(test)]
mod tests {
    use super::*;

    const ADDRESS: &str = "rediss://:local@localhost:6390";

    /// Whether the CA of `make aws-up` is trusted depends on `SSL_CERT_FILE`.
    async fn connect() -> Result<RedisSessionDetector> {
        shortas_common::install_crypto_provider();
        RedisSessionDetector::new(&Redis { host: ADDRESS.into(), password: String::new() }).await
    }

    #[tokio::test]
    #[ignore = "needs Redis over TLS and its CA in SSL_CERT_FILE"]
    async fn sessions_are_detected_over_tls() {
        let detector = connect().await.unwrap();
        let (route, ip, now) = (ulid::Ulid::generate().to_string(), "192.0.2.1".parse().unwrap(), Utc::now());
        for count in 1..=3 {
            assert_eq!(detector.detect(&route, &ip, &now).await.unwrap().count, count);
        }
        let other = "192.0.2.2".parse().unwrap();
        assert_eq!(detector.detect(&route, &other, &now).await.unwrap().count, 1);
    }

    #[tokio::test]
    #[ignore = "needs Redis over TLS, without its CA in SSL_CERT_FILE"]
    async fn an_untrusted_certificate_is_refused() {
        let error = format!("{:#}", connect().await.err().expect("connected"));
        assert!(error.contains("connecting to Redis at localhost:6390 failed"), "{error}");
        assert!(error.contains("certificate"), "{error}");
        assert!(!error.contains("local@"), "{error}");
    }
}
