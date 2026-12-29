//! Leaves out requests for a while after repeated failures.

use std::time::Duration;

use tokio::time::Instant;

/// Failures in a row before the first pause.
const FAILURES: u32 = 3;
const PAUSE: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq)]
pub enum Next {
    Ask,
    /// The first request after a pause.
    TryAgain,
    LeaveOut,
}

#[derive(Debug, Default)]
pub struct Pause {
    failures: u32,
    until: Option<Instant>,
}

impl Pause {
    pub fn next(&self) -> Next {
        match self.until {
            None => Next::Ask,
            Some(until) if Instant::now() >= until => Next::TryAgain,
            Some(_) => Next::LeaveOut,
        }
    }

    pub fn succeeded(&mut self) {
        *self = Self::default();
    }

    /// Returns whether requests are left out from now on.
    pub fn failed(&mut self) -> bool {
        self.failures += 1;
        if self.failures >= FAILURES {
            self.until = Some(Instant::now() + PAUSE);
        }
        self.until.is_some()
    }
}

#[cfg(test)]
mod tests {
    use tokio::time::advance;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn pauses_after_three_failures_in_a_row() {
        let mut pause = Pause::default();
        assert!(!pause.failed());
        assert!(!pause.failed());
        pause.succeeded();
        assert!(!pause.failed());
        assert!(!pause.failed());
        assert_eq!(pause.next(), Next::Ask);
        assert!(pause.failed());
        assert_eq!(pause.next(), Next::LeaveOut);
    }

    #[tokio::test(start_paused = true)]
    async fn tries_once_after_each_pause() {
        let mut pause = Pause::default();
        while !pause.failed() {}
        for _ in 0..3 {
            advance(PAUSE - Duration::from_millis(1)).await;
            assert_eq!(pause.next(), Next::LeaveOut);
            advance(Duration::from_millis(1)).await;
            assert_eq!(pause.next(), Next::TryAgain);
            assert!(pause.failed());
        }
        advance(PAUSE).await;
        pause.succeeded();
        assert_eq!(pause.next(), Next::Ask);
    }
}
