//! Sends a producer's batches to a NATS stream.

use std::{
    future::IntoFuture,
    sync::atomic::{AtomicBool, Ordering},
};

use anyhow::{bail, Context as _, Result};
use async_nats::{
    connection::State,
    jetstream::{context::PublishErrorKind, Context},
    Client,
};
use futures::future::join_all;
use tokio::time::{timeout_at, Instant};

use crate::{
    producer::{Put, ATTEMPT_TIMEOUT},
    settings::Nats,
};

pub(crate) struct NatsPut {
    client: Client,
    context: Context,
    nats: Nats,
    stream: String,
    /// The stream was found, or created.
    exists: AtomicBool,
}

impl NatsPut {
    /// Connects in the background, so a service can start before NATS.
    pub async fn new(nats: &Nats, stream: &str) -> Result<Self> {
        let client = super::options(nats)
            .retry_on_initial_connect()
            .connect(super::servers(nats)?)
            .await
            .context("connecting to NATS failed")?;
        Ok(Self {
            context: super::jetstream(client.clone()),
            client,
            nats: nats.clone(),
            stream: stream.to_string(),
            exists: AtomicBool::new(false),
        })
    }
}

#[async_trait::async_trait]
impl Put for NatsPut {
    /// Keys aren't needed: a NATS stream keeps the order of all its records.
    async fn put(&self, records: Vec<(String, Vec<u8>)>) -> Result<Vec<bool>> {
        // The client would keep the records and send them later, next to
        // their repetition.
        if self.client.connection_state() != State::Connected {
            bail!("not connected to NATS");
        }
        if !self.exists.load(Ordering::Relaxed) {
            super::stream(&self.context, &self.nats, &self.stream).await?;
            self.exists.store(true, Ordering::Relaxed);
        }

        let deadline = Instant::now() + ATTEMPT_TIMEOUT;
        let count = records.len();
        let mut sent = Vec::with_capacity(count);
        for (_, data) in records {
            match timeout_at(deadline, self.context.publish(self.stream.clone(), data.into())).await {
                Ok(Ok(confirmation)) => sent.push(confirmation),
                Ok(Err(error)) => {
                    tracing::warn!(stream = self.stream, %error, "Sending to NATS failed");
                    break;
                }
                Err(_) => break,
            }
        }
        let confirmations = sent.into_iter().map(|sent| timeout_at(deadline, sent.into_future()));
        let mut failure = None;
        let mut accepted: Vec<bool> = join_all(confirmations)
            .await
            .into_iter()
            .map(|confirmed| match confirmed {
                Ok(Ok(_)) => true,
                Ok(Err(error)) => {
                    if error.kind() == PublishErrorKind::StreamNotFound {
                        self.exists.store(false, Ordering::Relaxed);
                    }
                    failure = Some(error.to_string());
                    false
                }
                Err(_) => {
                    failure = Some("timed out".into());
                    false
                }
            })
            .collect();
        accepted.resize(count, false);
        if let Some(error) = failure {
            let refused = accepted.iter().filter(|accepted| !**accepted).count();
            tracing::warn!(stream = self.stream, refused, error, "NATS did not confirm records");
        }
        Ok(accepted)
    }
}
