use serde::Deserialize;

/// Message received when a domain's verification status changes
#[derive(Debug, Deserialize)]
pub struct DomainStateChangedMessage {
    pub domain_name: String,
    pub owner_id: String,
    pub status: String,
}
