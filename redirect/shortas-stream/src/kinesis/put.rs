//! Sends a producer's batches to a Kinesis stream.

use anyhow::{bail, Result};
use aws_sdk_kinesis::{
    config::{retry::RetryConfig, timeout::TimeoutConfig},
    primitives::Blob,
    types::PutRecordsRequestEntry,
    Client,
};

use crate::producer::{Put, ATTEMPT_TIMEOUT};

use super::describe;

pub(crate) struct KinesisPut {
    pub client: Client,
    pub stream: String,
}

impl KinesisPut {
    pub async fn new(stream: &str) -> Self {
        // Failed sends are repeated by the producer, where they are counted.
        let config = aws_sdk_kinesis::config::Builder::from(&super::aws_config().await)
            .retry_config(RetryConfig::disabled())
            .timeout_config(TimeoutConfig::builder().operation_timeout(ATTEMPT_TIMEOUT).build())
            .build();
        Self { client: Client::from_conf(config), stream: stream.to_string() }
    }
}

#[async_trait::async_trait]
impl Put for KinesisPut {
    async fn put(&self, records: Vec<(String, Vec<u8>)>) -> Result<Vec<bool>> {
        let entries = records
            .into_iter()
            .map(|(key, data)| Ok(PutRecordsRequestEntry::builder().partition_key(key).data(Blob::new(data)).build()?))
            .collect::<Result<Vec<_>>>()?;
        let count = entries.len();
        let output = self
            .client
            .put_records()
            .stream_name(&self.stream)
            .set_records(Some(entries))
            .send()
            .await
            .map_err(describe)?;
        let results = output.records();
        if results.len() != count {
            bail!("{} answers for {count} records", results.len());
        }
        if let Some(refused) = results.iter().find(|r| r.error_code().is_some()) {
            tracing::warn!(
                stream = self.stream,
                refused = output.failed_record_count(),
                code = refused.error_code(),
                "Kinesis refused records"
            );
        }
        Ok(results.iter().map(|r| r.error_code().is_none()).collect())
    }
}
