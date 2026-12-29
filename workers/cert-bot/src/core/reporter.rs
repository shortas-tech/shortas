use async_trait::async_trait;

use crate::adapters::rabbitmq::CertificateReport;

/// Tells others about the certificate of a domain.
#[async_trait]
pub trait CertificateReporter: Send + Sync {
    /// Returns once the report was accepted or could not be delivered, which
    /// is only logged: it is repeated after the next check of the domain.
    async fn report(&self, report: CertificateReport);
}
