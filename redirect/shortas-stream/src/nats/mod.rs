//! NATS JetStream: a reader for a stream, and publishing.
//!
//! Each stream has one subject, named like it. Streams and the bucket with
//! the readers' positions are created when they are missing.

pub(crate) mod lease;
pub(crate) mod put;
pub(crate) mod source;
#[cfg(test)]
mod tests;

use std::time::Duration;

use anyhow::{Context as _, Result};
use async_nats::{
    jetstream::{
        self,
        context::ContextBuilder,
        kv,
        stream::{DiscardPolicy, StorageType, Stream},
        Context,
    },
    Client, ConnectOptions, ServerAddr,
};

use crate::{producer::ATTEMPT_TIMEOUT, settings::Nats};

const MAX_RECONNECT_DELAY: Duration = Duration::from_secs(1);
/// Removing repeated records by ID isn't used. This is the least NATS accepts.
const DUPLICATE_WINDOW: Duration = Duration::from_millis(100);

fn options(nats: &Nats) -> ConnectOptions {
    let options = ConnectOptions::new()
        .name(env!("CARGO_PKG_NAME"))
        .request_timeout(Some(ATTEMPT_TIMEOUT))
        .max_reconnects(None)
        .reconnect_delay_callback(|attempts| {
            (Duration::from_millis(50) * 2u32.saturating_pow(attempts.min(10) as u32)).min(MAX_RECONNECT_DELAY)
        });
    match (&nats.user, &nats.password) {
        (Some(user), Some(password)) => options.user_and_password(user.clone(), password.clone()),
        _ => options,
    }
}

fn servers(nats: &Nats) -> Result<Vec<ServerAddr>> {
    nats.url
        .split(',')
        .map(|url| url.trim().parse().context("event_stream.nats.url has an invalid address"))
        .collect()
}

fn jetstream(client: Client) -> Context {
    ContextBuilder::new().timeout(ATTEMPT_TIMEOUT).ack_timeout(ATTEMPT_TIMEOUT).build(client)
}

/// The stream, created if it is missing.
async fn stream(context: &Context, nats: &Nats, name: &str) -> Result<Stream> {
    context
        .get_or_create_stream(jetstream::stream::Config {
            name: name.into(),
            subjects: vec![name.into()],
            num_replicas: nats.replicas,
            storage: StorageType::File,
            max_bytes: i64::from(nats.max_gigabytes) * 1_000_000_000,
            max_age: Duration::from_secs(u64::from(nats.max_age_hours) * 3_600),
            discard: DiscardPolicy::Old,
            duplicate_window: DUPLICATE_WINDOW,
            ..Default::default()
        })
        .await
        .with_context(|| format!("opening the stream {name} failed"))
}

/// The bucket of positions, created if it is missing.
async fn positions(context: &Context, nats: &Nats) -> Result<kv::Store> {
    let bucket = &nats.positions_bucket;
    if let Ok(store) = context.get_key_value(bucket).await {
        return Ok(store);
    }
    context
        .create_key_value(kv::Config {
            bucket: bucket.clone(),
            history: 1,
            num_replicas: nats.replicas,
            storage: StorageType::File,
            ..Default::default()
        })
        .await
        .with_context(|| format!("opening the bucket {bucket} failed"))
}
