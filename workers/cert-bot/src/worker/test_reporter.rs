use std::sync::Mutex;

use crate::adapters::rabbitmq::CertificateReport;
use crate::core::CertificateReporter;

/// Keeps the reports for a test to read.
#[derive(Default)]
pub struct Reports(Mutex<Vec<CertificateReport>>);

impl Reports {
    pub fn taken(&self) -> Vec<CertificateReport> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

#[async_trait::async_trait]
impl CertificateReporter for Reports {
    async fn report(&self, report: CertificateReport) {
        self.0.lock().unwrap().push(report);
    }
}
