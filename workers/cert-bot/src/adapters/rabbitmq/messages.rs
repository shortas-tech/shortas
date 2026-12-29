use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Message received when a domain's verification status changes
#[derive(Debug, Deserialize)]
pub struct DomainStateChangedMessage {
    pub domain_name: String,
    pub owner_id: String,
    pub status: String,
}

/// Message published about the certificate of a domain
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "lowercase")]
pub enum CertificateReport {
    /// The domain has a certificate.
    Issued {
        domain_name: String,
        /// Milliseconds since the epoch.
        #[serde(with = "chrono::serde::ts_milliseconds")]
        expires_at: DateTime<Utc>,
    },
    /// An order was given up. An earlier certificate stays in use.
    Failed { domain_name: String },
}
