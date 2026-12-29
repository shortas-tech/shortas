//! Stopping a service without losing what it is doing.

use std::{future::Future, io, time::Duration};

use serde::Deserialize;
use tokio::signal::unix::{signal, SignalKind};
pub use tokio_util::sync::CancellationToken;

/// How long the steps of stopping may take. Together they must be shorter
/// than the time after which the platform kills the service: 10 seconds for
/// Docker, 30 for Kubernetes and ECS.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct ShutdownSettings {
    /// How long new requests are still accepted, for load balancers that take
    /// a while to notice that the service is no longer ready.
    pub accept_seconds: u64,
    /// Longest that open requests get to finish after that.
    pub request_seconds: u64,
    /// Longest that background work gets to finish after that.
    pub finish_seconds: u64,
}

impl Default for ShutdownSettings {
    fn default() -> Self {
        Self { accept_seconds: 0, request_seconds: 5, finish_seconds: 4 }
    }
}

impl ShutdownSettings {
    pub fn accept(&self) -> Duration {
        Duration::from_secs(self.accept_seconds)
    }

    pub fn requests(&self) -> Duration {
        Duration::from_secs(self.request_seconds)
    }

    pub fn finish(&self) -> Duration {
        Duration::from_secs(self.finish_seconds)
    }

    /// The limit for a service without requests, which can use their time.
    pub fn work(&self) -> Duration {
        self.requests() + self.finish()
    }
}

/// A token that SIGTERM or SIGINT cancels. Call it early in `main`: a signal
/// that arrives before is ignored in a container and ends the process
/// elsewhere.
pub fn on_signal() -> io::Result<CancellationToken> {
    let mut term = signal(SignalKind::terminate())?;
    let mut int = signal(SignalKind::interrupt())?;
    let token = CancellationToken::new();
    let cancel = token.clone();
    tokio::spawn(async move {
        tokio::select! {
            _ = term.recv() => {},
            _ = int.recv() => {},
        }
        tracing::info!("Shutting down");
        cancel.cancel();
    });
    Ok(token)
}

/// Runs `work`, which should end soon after `stop` is cancelled. Gives up
/// `limit` after that, and returns `None`.
pub async fn finish_within<T>(limit: Duration, stop: &CancellationToken, work: impl Future<Output = T>) -> Option<T> {
    tokio::select! {
        biased;
        result = work => Some(result),
        _ = async { stop.cancelled().await; tokio::time::sleep(limit).await } => {
            tracing::error!("Work did not stop within {limit:?}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn both_signals_cancel_the_token() {
        for name in ["-TERM", "-INT"] {
            let stop = on_signal().unwrap();
            assert!(!stop.is_cancelled());
            let pid = std::process::id().to_string();
            assert!(std::process::Command::new("kill").args([name, &pid]).status().unwrap().success());
            tokio::time::timeout(Duration::from_secs(5), stop.cancelled()).await.expect(name);
        }
    }

    #[test]
    fn the_defaults_fit_the_time_docker_gives() {
        let settings = ShutdownSettings::default();
        assert!(settings.accept() + settings.work() < Duration::from_secs(10));
    }

    #[tokio::test(start_paused = true)]
    async fn work_has_no_limit_before_the_stop_and_one_after() {
        let stop = CancellationToken::new();
        let limit = Duration::from_secs(5);
        let long = async { tokio::time::sleep(Duration::from_secs(3600)).await };
        assert_eq!(finish_within(limit, &stop, long).await, Some(()));

        stop.cancel();
        let short = async { tokio::time::sleep(Duration::from_secs(4)).await };
        assert_eq!(finish_within(limit, &stop, short).await, Some(()));
        assert_eq!(finish_within(limit, &stop, std::future::pending::<()>()).await, None);
    }
}
