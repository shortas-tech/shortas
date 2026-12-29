use anyhow::Result;

#[async_trait::async_trait]
pub trait ClickAggsRegistrar: Send + Sync {
    /// Returns whether the click will be published. One that never can be is
    /// skipped and counted, because an error repeats its whole batch.
    async fn register(&self, id: String, message: Vec<u8>) -> Result<bool>;

    /// Returns once every registered click is published.
    async fn flush(&self) -> Result<()> {
        Ok(())
    }
}
