//! Sends numbered clicks like Click Router would: a click is held and sent
//! again until three servers' majority confirmed it.

use std::{
    collections::BTreeMap,
    ops::Range,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use async_nats::jetstream::Context;
use bytes::Bytes;
use tokio::{sync::Semaphore, time::sleep};

const SIZE: usize = 600;

#[derive(Default)]
pub struct Sent {
    pub seconds: f64,
    /// Milliseconds from the first attempt to the confirmation.
    pub delays: Vec<u32>,
    /// Failed attempts by reason.
    pub failures: BTreeMap<String, u64>,
    /// Most clicks waiting for a confirmation at one time.
    pub most_waiting: usize,
}

impl Sent {
    pub fn delay(&mut self, percent: usize) -> u32 {
        if self.delays.is_empty() {
            return 0;
        }
        let at = (self.delays.len() - 1) * percent / 100;
        *self.delays.select_nth_unstable(at).1
    }
}

fn click(id: u64) -> Bytes {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
    let mut click = Vec::with_capacity(SIZE);
    click.extend(id.to_le_bytes());
    click.extend(now.to_le_bytes());
    // Different in every click, so it can't be compressed away.
    let mut random = id.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    while click.len() < SIZE {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        click.extend(random.to_le_bytes());
    }
    click.truncate(SIZE);
    click.into()
}

/// Returns once all `ids` are confirmed. Without a `rate`, as fast as
/// `waiting` unconfirmed clicks at a time allow.
pub async fn publish(js: &Context, stream: &str, ids: Range<u64>, rate: Option<u64>, waiting: usize) -> Result<Sent> {
    let sent = Arc::new(Mutex::new(Sent::default()));
    let permits = Arc::new(Semaphore::new(waiting));
    let started = Instant::now();
    let first = ids.start;
    for id in ids {
        if let Some(rate) = rate {
            let due = Duration::from_secs_f64((id - first) as f64 / rate as f64);
            let ahead = due.saturating_sub(started.elapsed());
            if ahead > Duration::from_millis(2) {
                sleep(ahead).await;
            }
        }
        let permit = permits.clone().acquire_owned().await?;
        let held = waiting - permits.available_permits();
        {
            let mut sent = sent.lock().unwrap();
            sent.most_waiting = sent.most_waiting.max(held);
        }
        let (js, stream, sent) = (js.clone(), stream.to_owned(), sent.clone());
        tokio::spawn(async move {
            let click = click(id);
            let first_try = Instant::now();
            let mut pause = Duration::from_millis(50);
            loop {
                let result = match js.publish(stream.clone(), click.clone()).await {
                    Ok(confirmation) => confirmation.await.map(drop),
                    Err(e) => Err(e),
                };
                match result {
                    Ok(()) => break,
                    Err(e) => *sent.lock().unwrap().failures.entry(e.to_string()).or_default() += 1,
                }
                sleep(pause).await;
                pause = (pause * 2).min(Duration::from_secs(1));
            }
            sent.lock().unwrap().delays.push(first_try.elapsed().as_millis() as u32);
            drop(permit);
        });
    }
    // All permits are back when every click is confirmed.
    let _all = permits.acquire_many(waiting as u32).await?;
    let mut sent = std::mem::take(&mut *sent.lock().unwrap());
    sent.seconds = started.elapsed().as_secs_f64();
    Ok(sent)
}
