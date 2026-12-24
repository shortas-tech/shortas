use std::collections::HashMap;

use anyhow::Result;
use chrono::{DateTime, Utc};

use aws_config::SdkConfig;
use aws_sdk_dynamodb::operation::get_item::GetItemOutput;
use aws_sdk_dynamodb::types::AttributeValue;
use aws_sdk_dynamodb::Client;

use crate::core::crypto_store::certificate_expiry;
use crate::core::CryptoStore;
use crate::model::{CertificateInfo, Keycert};

#[derive(Clone, Debug)]
pub struct DynamoCryptoStore {
    client: Client,
    encryption_table: String,
}

impl DynamoCryptoStore {
    pub fn new(sdk_config: &SdkConfig, encryption_table: String) -> Self {
        Self {
            encryption_table,
            client: Client::new(sdk_config),
        }
    }

    fn to_entity(&self, model: GetItemOutput) -> Option<Keycert> {
        use base64::{Engine as _, engine::general_purpose::STANDARD};

        model.item.map_or(None, |item| {
            let mut result = Keycert::new();

            if let Some(key) = item.get("key") {
                let key_str = key.as_s().unwrap();
                // Try to decode as base64, fallback to raw bytes
                let key_bytes = STANDARD.decode(key_str).unwrap_or_else(|_| key_str.as_bytes().to_vec());
                result = result.key(key_bytes);
            }

            if let Some(cert) = item.get("cert") {
                let cert_str = cert.as_s().unwrap();
                // Try to decode as base64, fallback to raw bytes
                let cert_bytes = STANDARD.decode(cert_str).unwrap_or_else(|_| cert_str.as_bytes().to_vec());
                result = result.cert(cert_bytes);
            }

            if let Some(ocsp) = item.get("ocsp_resp") {
                let ocsp_str = ocsp.as_s().unwrap();
                let ocsp_bytes = STANDARD.decode(ocsp_str).unwrap_or_else(|_| ocsp_str.as_bytes().to_vec());
                result.ocsp_resp = ocsp_bytes;
            }

            Some(result)
        })
    }
}

impl DynamoCryptoStore {
    /// Replaces the domain's certificate, or adds it. An existing owner is kept
    /// unless a new one is given.
    async fn replace(&self, hostname: &str, certificate: &Keycert, owner_id: Option<&str>) -> Result<()> {
        use base64::{Engine as _, engine::general_purpose::STANDARD};

        let expires_at = certificate_expiry(&certificate.cert).map(|at| at.timestamp_millis().to_string());
        let ocsp_resp = Some(&certificate.ocsp_resp).filter(|ocsp| !ocsp.is_empty());
        let mut set = vec!["#key = :key", "#cert = :cert"];
        let mut remove = Vec::new();
        let mut update = self
            .client
            .update_item()
            .table_name(&self.encryption_table)
            .key("hostname", AttributeValue::S(hostname.to_ascii_lowercase()))
            .expression_attribute_names("#key", "key")
            .expression_attribute_names("#cert", "cert")
            .expression_attribute_values(":key", AttributeValue::S(STANDARD.encode(&certificate.key)))
            .expression_attribute_values(":cert", AttributeValue::S(STANDARD.encode(&certificate.cert)));
        match ocsp_resp {
            Some(ocsp) => {
                set.push("ocsp_resp = :ocsp_resp");
                update = update.expression_attribute_values(":ocsp_resp", AttributeValue::S(STANDARD.encode(ocsp)));
            }
            None => remove.push("ocsp_resp"),
        }
        match expires_at {
            Some(expires_at) => {
                set.push("expires_at = :expires_at");
                update = update.expression_attribute_values(":expires_at", AttributeValue::N(expires_at));
            }
            None => remove.push("expires_at"),
        }
        if let Some(owner_id) = owner_id {
            set.push("owner_id = :owner_id");
            update = update.expression_attribute_values(":owner_id", AttributeValue::S(owner_id.to_string()));
        }
        let mut expression = format!("SET {}", set.join(", "));
        if !remove.is_empty() {
            expression.push_str(&format!(" REMOVE {}", remove.join(", ")));
        }
        update.update_expression(expression).send().await?;
        Ok(())
    }
}

#[async_trait::async_trait()]
impl CryptoStore for DynamoCryptoStore {
    async fn store_certificate(&self, hostname: &str, certificate: &Keycert) -> Result<()> {
        self.store_certificate_with_owner(hostname, certificate, None).await
    }

    async fn store_certificate_with_owner(
        &self,
        hostname: &str,
        certificate: &Keycert,
        owner_id: Option<&str>,
    ) -> Result<()> {
        self.replace(hostname, certificate, owner_id).await
    }

    async fn update_certificate(&self, hostname: &str, certificate: &Keycert) -> Result<()> {
        self.replace(hostname, certificate, None).await
    }

    async fn delete_certificate(&self, hostname: &str) -> Result<()> {
        self.client
            .delete_item()
            .table_name(&self.encryption_table)
            .key("hostname", AttributeValue::S(hostname.to_ascii_lowercase()))
            .send()
            .await?;
        Ok(())
    }

    async fn invalidate_certificate(&self, _: &str) -> Result<()> {
        Ok(())
    }

    async fn get_certificate(&self, server_name: &str) -> Result<Option<Keycert>> {
        let item = self
            .client
            .get_item()
            .table_name(&self.encryption_table)
            .set_key(Some(HashMap::from([(
                String::from("hostname"),
                AttributeValue::S(server_name.to_ascii_lowercase()),
            )])))
            .send()
            .await;

        let result = match item {
            Ok(item_output) => Ok(self.to_entity(item_output)),
            Err(e) => Err(e),
        };

        Ok(result?)
    }

    async fn get_certificates_expiring_before(
        &self,
        before: DateTime<Utc>,
    ) -> Result<Vec<CertificateInfo>> {
        // Cert Bot asks once a day, so reading the whole table is fine.
        let mut items = self
            .client
            .scan()
            .table_name(&self.encryption_table)
            .filter_expression("expires_at < :before")
            .projection_expression("hostname, owner_id, expires_at")
            .expression_attribute_values(":before", AttributeValue::N(before.timestamp_millis().to_string()))
            .into_paginator()
            .items()
            .send();
        let mut found = Vec::new();
        while let Some(item) = items.next().await {
            let item = item?;
            let text = |name: &str| item.get(name).and_then(|v| v.as_s().ok()).cloned();
            let expires_at = item.get("expires_at").and_then(|v| v.as_n().ok()).and_then(|n| n.parse().ok());
            if let Some(domain) = text("hostname") {
                found.push(CertificateInfo {
                    domain,
                    owner_id: text("owner_id"),
                    expires_at: expires_at.and_then(DateTime::from_timestamp_millis),
                });
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_sdk_dynamodb::types::{AttributeDefinition, BillingMode, KeySchemaElement, KeyType, ScalarAttributeType};

    /// Run against DynamoDB Local with `TEST_DYNAMODB_URL` and any AWS
    /// credentials and region set.
    #[tokio::test]
    #[ignore = "needs DynamoDB"]
    async fn storing_replaces_keeps_owner_and_finds_expiring() {
        let config = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .endpoint_url(std::env::var("TEST_DYNAMODB_URL").unwrap())
            .load()
            .await;
        let table = "certificates-test";
        let store = DynamoCryptoStore::new(&config, table.into());
        let _ = store.client.delete_table().table_name(table).send().await;
        store
            .client
            .create_table()
            .table_name(table)
            .billing_mode(BillingMode::PayPerRequest)
            .attribute_definitions(
                AttributeDefinition::builder()
                    .attribute_name("hostname")
                    .attribute_type(ScalarAttributeType::S)
                    .build()
                    .unwrap(),
            )
            .key_schema(KeySchemaElement::builder().attribute_name("hostname").key_type(KeyType::Hash).build().unwrap())
            .send()
            .await
            .unwrap();
        // Expires in 2030.
        let real = include_bytes!("../../../../tests/data/expires-2030.pem");
        let keycert = |cert: &[u8]| Keycert { key: b"key".to_vec(), cert: cert.to_vec(), ocsp_resp: vec![] };

        store.store_certificate_with_owner("a.test", &keycert(b"old"), Some("owner")).await.unwrap();
        store.store_certificate("A.test", &keycert(real)).await.unwrap();
        store.update_certificate("b.test", &keycert(b"no expiry")).await.unwrap();
        let found = store.get_certificate("a.test").await.unwrap().unwrap();
        assert_eq!((found.key.as_slice(), found.cert.as_slice()), (b"key".as_slice(), real.as_slice()));

        let at = |year: i32| chrono::TimeZone::with_ymd_and_hms(&Utc, year, 1, 1, 0, 0, 0).unwrap();
        assert!(store.get_certificates_expiring_before(at(2029)).await.unwrap().is_empty());
        let expiring = store.get_certificates_expiring_before(at(2032)).await.unwrap();
        assert_eq!(expiring.len(), 1);
        assert_eq!((expiring[0].domain.as_str(), expiring[0].owner_id.as_deref()), ("a.test", Some("owner")));
        assert!(expiring[0].expires_at.unwrap() > at(2029));

        store.delete_certificate("a.test").await.unwrap();
        assert!(store.get_certificate("a.test").await.unwrap().is_none());
    }
}
