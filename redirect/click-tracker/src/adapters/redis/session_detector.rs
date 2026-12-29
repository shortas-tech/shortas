use std::time::Duration;

use anyhow::{Context, Result, ensure};
use chrono::DateTime;
use redis::Client;
use redis::Script;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use tokio::{sync::Mutex, time::timeout};
use tracing::info;

use crate::{
    core::session::{Session, SessionDetector, Visit},
    metrics::SESSION_STORE_PAUSED,
};

use super::{
    pause::{Next, Pause},
    settings::Redis,
};

/// A visitor's next click within this time belongs to the same session.
const WINDOW: Duration = Duration::from_secs(30 * 60);
/// How long a visitor is remembered: the window, and as long again in which
/// tracking may pause.
const REMEMBERED: Duration = Duration::from_secs(60 * 60);

/// Longest a batch waits for its sessions.
const REQUEST_TIMEOUT: Duration = Duration::from_millis(500);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_RETRIES: usize = 5;
const MAX_RETRY_DELAY: Duration = Duration::from_secs(1);

/// Takes the visits in order: a key and a time for each, after the window and
/// how long to remember, all in milliseconds. Returns when each one's session
/// started and how many clicks it has.
///
/// A visitor is stored as `first last count`. The click that started the
/// session starts it again when it is repeated, because it may not have been
/// published the first time. An older click never starts one.
const LUA_SCRIPT: &str = r#"
    local window, remembered = tonumber(ARGV[1]), ARGV[2]
    local answer = {}
    for i, key in ipairs(KEYS) do
        local click = tonumber(ARGV[i + 2])
        local first, last, count
        local stored = redis.call('GET', key)
        if stored then
            first, last, count = string.match(stored, '^(%-?%d+) (%-?%d+) (%d+)$')
            first, last, count = tonumber(first), tonumber(last), tonumber(count)
        end

        if last and click == first then
            count = 1
        else
            if not last or click - last > window then
                first, last, count = click, click, 1
            else
                last, count = math.max(last, click), count + 1
            end
            redis.call('SET', key, string.format('%.0f %.0f %.0f', first, last, count), 'PX', remembered)
        end
        answer[2 * i - 1] = first
        answer[2 * i] = count
    end
    return answer
"#;

pub struct RedisSessionDetector {
    client: Client,
    script: Script,
    state: Mutex<State>,
}

struct State {
    connection: ConnectionManager,
    pause: Pause,
}

fn connection_config() -> ConnectionManagerConfig {
    ConnectionManagerConfig::new()
        .set_connection_timeout(Some(CONNECT_TIMEOUT))
        // `detect` has its own limit.
        .set_response_timeout(None)
        .set_number_of_retries(CONNECT_RETRIES)
        .set_max_delay(MAX_RETRY_DELAY)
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
        let connection = ConnectionManager::new_with_config(client.clone(), connection_config())
            .await
            .with_context(|| format!("connecting to Redis at {address} failed"))?;

        info!("  redis -> Connection manager established successfully");

        Ok(Self {
            client,
            script: Script::new(LUA_SCRIPT),
            state: Mutex::new(State { connection, pause: Pause::default() }),
        })
    }

    async fn ask(&self, connection: &mut ConnectionManager, visits: &[Visit]) -> Result<Vec<Option<Session>>> {
        let mut call = self.script.prepare_invoke();
        call.arg(WINDOW.as_millis() as u64).arg(REMEMBERED.as_millis() as u64);
        for visit in visits {
            call.key(format!("session:{}:{}", visit.route_id, visit.ip)).arg(visit.time.timestamp_millis());
        }
        let answer: Vec<i64> = timeout(REQUEST_TIMEOUT, call.invoke_async(connection)).await.context("timed out")??;
        ensure!(answer.len() == 2 * visits.len(), "{} numbers for {} visits", answer.len(), visits.len());
        answer
            .chunks_exact(2)
            .map(|session| {
                let first = DateTime::from_timestamp_millis(session[0]).context("a session has an invalid start")?;
                Ok(Some(Session { first, count: session[1] as u128 }))
            })
            .collect()
    }
}

#[async_trait::async_trait]
impl SessionDetector for RedisSessionDetector {
    async fn detect(&self, visits: &[Visit]) -> Vec<Option<Session>> {
        if visits.is_empty() {
            return vec![];
        }
        let mut state = self.state.lock().await;
        match state.pause.next() {
            Next::Ask => {}
            Next::LeaveOut => return vec![None; visits.len()],
            // The old connection may seem open long after its server is gone.
            Next::TryAgain => match ConnectionManager::new_lazy_with_config(self.client.clone(), connection_config()) {
                Ok(connection) => state.connection = connection,
                Err(error) => tracing::error!(%error, "Preparing a connection to Redis failed"),
            },
        }
        let result = self.ask(&mut state.connection, visits).await;
        match result {
            Ok(sessions) => {
                state.pause.succeeded();
                SESSION_STORE_PAUSED.set(0);
                sessions
            }
            Err(error) => {
                let paused = state.pause.failed();
                SESSION_STORE_PAUSED.set(paused.into());
                tracing::error!(error = %format!("{error:#}"), visits = visits.len(), paused, "Finding sessions failed");
                vec![None; visits.len()]
            }
        }
    }
}
