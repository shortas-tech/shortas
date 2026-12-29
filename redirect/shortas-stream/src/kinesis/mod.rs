//! Kinesis streams: a reader for all shards of a stream, and publishing.

pub mod lease;
pub(crate) mod put;
pub mod source;
#[cfg(test)]
mod tests;

/// Credentials come from the role the service runs under. Endpoints can be
/// changed with `AWS_ENDPOINT_URL_KINESIS` and `AWS_ENDPOINT_URL_DYNAMODB`.
pub(crate) async fn aws_config() -> aws_config::SdkConfig {
    aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await
}

/// An error of the AWS SDK with its causes, which its own text leaves out.
pub(crate) fn describe<E: std::error::Error>(error: E) -> anyhow::Error {
    anyhow::anyhow!("{}", aws_sdk_kinesis::error::DisplayErrorContext(&error))
}
