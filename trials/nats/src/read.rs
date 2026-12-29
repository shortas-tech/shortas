//! Reads clicks in batches, stores them in a file, and only then saves its
//! position. Started again, it continues from there.

use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::Path,
    time::Duration,
};

use anyhow::{anyhow, ensure, Result};
use async_nats::jetstream::{
    consumer::{pull::OrderedConfig, DeliverPolicy},
    kv, Context,
};
use futures::StreamExt;
use tokio::time::{sleep, timeout_at, Instant};

use crate::servers;

const BATCH: usize = 1000;
const BATCH_TIME: Duration = Duration::from_millis(200);

pub async fn read(stream: &str, file: &Path, die: bool) -> Result<()> {
    let mut file = OpenOptions::new().create(true).append(true).open(file)?;
    loop {
        let result = follow(stream, &mut file, die).await;
        eprintln!("reader: {:#}; reconnecting", result.unwrap_err());
        sleep(Duration::from_millis(500)).await;
    }
}

async fn follow(stream: &str, file: &mut File, die: bool) -> Result<()> {
    let js: Context = servers::connect().await?;
    let store = servers::positions(&js).await?;
    let mut position = servers::position(&store, stream).await?;
    let consumer = js
        .get_stream(stream)
        .await?
        .create_consumer(OrderedConfig {
            deliver_policy: DeliverPolicy::ByStartSequence {
                start_sequence: position + 1,
            },
            ..Default::default()
        })
        .await?;
    let mut messages = consumer.messages().await?;
    loop {
        let mut next = Some(messages.next().await);
        let deadline = Instant::now() + BATCH_TIME;
        let mut batch = Vec::with_capacity(BATCH * 16);
        while let Some(message) = next {
            let message = message.ok_or_else(|| anyhow!("the stream ended"))??;
            let sequence = message.info().map_err(|e| anyhow!("{e}"))?.stream_sequence;
            ensure!(sequence == position + 1, "skipped from {position} to {sequence}");
            position = sequence;
            batch.extend(&message.payload[..8]);
            batch.extend(sequence.to_le_bytes());
            next = match batch.len() < BATCH * 16 {
                true => timeout_at(deadline, messages.next()).await.ok(),
                false => None,
            };
        }
        file.write_all(&batch)?;
        if die {
            std::process::abort();
        }
        save(&store, stream, position).await?;
    }
}

async fn save(store: &kv::Store, stream: &str, position: u64) -> Result<()> {
    store.put(stream, position.to_string().into()).await?;
    Ok(())
}

/// What is in a reader's file, compared with the clicks 0 to `count` that
/// were confirmed.
#[derive(Debug, PartialEq)]
pub struct Stored {
    pub lost: u64,
    /// The same message stored twice: read again after a reader stopped.
    pub read_twice: u64,
    /// Two messages with the same click: sent again without need.
    pub sent_twice: u64,
}

pub fn check(file: &Path, count: u64) -> Result<Stored> {
    let mut bytes = Vec::new();
    File::open(file)?.read_to_end(&mut bytes)?;
    ensure!(bytes.len() % 16 == 0, "the file ends within a click");
    let number = |bytes: &[u8]| u64::from_le_bytes(bytes.try_into().unwrap());
    let mut sequences = vec![0u64; count as usize];
    let mut stored = Stored {
        lost: 0,
        read_twice: 0,
        sent_twice: 0,
    };
    for record in bytes.as_chunks::<16>().0 {
        let (id, sequence) = (number(&record[..8]), number(&record[8..]));
        ensure!(id < count, "click {id} was never sent");
        match &mut sequences[id as usize] {
            empty @ 0 => *empty = sequence,
            // A click sent twice and then read again counts as read twice.
            seen if sequence <= *seen => stored.read_twice += 1,
            seen => {
                *seen = sequence;
                stored.sent_twice += 1;
            }
        }
    }
    stored.lost = sequences.iter().filter(|sequence| **sequence == 0).count() as u64;
    Ok(stored)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_lost_and_repeated_clicks() {
        let path = std::env::temp_dir().join(format!("nats-trial-{}", std::process::id()));
        let records = [(0u64, 1u64), (1, 2), (1, 2), (3, 3), (0, 4)];
        let bytes: Vec<u8> = records
            .iter()
            .flat_map(|(id, at)| [id.to_le_bytes(), at.to_le_bytes()].concat())
            .collect();
        std::fs::write(&path, bytes).unwrap();
        let stored = check(&path, 5);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(
            stored.unwrap(),
            Stored {
                lost: 2,
                read_twice: 1,
                sent_twice: 1
            }
        );
    }
}
