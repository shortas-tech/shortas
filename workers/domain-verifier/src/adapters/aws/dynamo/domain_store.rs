use std::collections::HashMap;

use anyhow::{anyhow, Result};
use aws_config::SdkConfig;
use aws_sdk_dynamodb::error::DisplayErrorContext;
use aws_sdk_dynamodb::types::{AttributeValue, ReturnValue};
use aws_sdk_dynamodb::Client;
use chrono::{DateTime, Utc};

use crate::core::DomainStore;
use crate::model::{Domain, VerificationReason, VerificationStatus};

#[derive(Clone, Debug)]
pub struct DynamoDomainStore {
    client: Client,
    domains_table: String,
}

impl DynamoDomainStore {
    pub fn new(sdk_config: &SdkConfig, domains_table: String) -> Self {
        Self {
            domains_table,
            client: Client::new(sdk_config),
        }
    }

    fn domain_to_item(domain: &Domain) -> HashMap<String, AttributeValue> {
        let mut item = HashMap::new();
        item.insert("id".to_string(), AttributeValue::S(domain.id.clone()));
        item.insert("name".to_string(), AttributeValue::S(domain.name.clone()));
        item.insert(
            "owner_id".to_string(),
            AttributeValue::S(domain.owner_id.clone()),
        );
        item.insert(
            "status".to_string(),
            AttributeValue::S(domain.status.to_string()),
        );
        item.insert(
            "verification_reason".to_string(),
            AttributeValue::S(serde_json::to_string(&domain.verification_reason).unwrap_or_default()),
        );
        if let Some(last_check) = domain.last_check_at {
            item.insert(
                "last_check_at".to_string(),
                AttributeValue::N(last_check.timestamp_millis().to_string()),
            );
        }
        if let Some(next_check) = domain.next_check_at {
            item.insert(
                "next_check_at".to_string(),
                AttributeValue::N(next_check.timestamp_millis().to_string()),
            );
        }
        item.insert(
            "created_at".to_string(),
            AttributeValue::N(domain.created_at.timestamp_millis().to_string()),
        );
        // GSI for owner_id lookups
        if let Some(value) = &domain.txt_challenge_value {
            item.insert("txt_challenge_value".to_string(), AttributeValue::S(value.clone()));
        }
        item.insert(
            "skip_dns_checks".to_string(),
            AttributeValue::Bool(domain.skip_dns_checks),
        );
        item.insert(
            "owner_name".to_string(),
            AttributeValue::S(format!("{}#{}", domain.owner_id, domain.name.to_lowercase())),
        );
        item
    }

    fn item_to_domain(item: &HashMap<String, AttributeValue>) -> Result<Domain> {
        let id = item
            .get("id")
            .and_then(|v| v.as_s().ok())
            .ok_or_else(|| anyhow!("Missing id"))?
            .clone();

        let name = item
            .get("name")
            .and_then(|v| v.as_s().ok())
            .ok_or_else(|| anyhow!("Missing name"))?
            .clone();

        let owner_id = item
            .get("owner_id")
            .and_then(|v| v.as_s().ok())
            .ok_or_else(|| anyhow!("Missing owner_id"))?
            .clone();

        let status_str = item
            .get("status")
            .and_then(|v| v.as_s().ok())
            .unwrap_or(&"pending".to_string())
            .clone();

        let status = match status_str.as_str() {
            "verified" => VerificationStatus::Verified,
            "failed" => VerificationStatus::Failed,
            _ => VerificationStatus::Pending,
        };

        let verification_reason = item
            .get("verification_reason")
            .and_then(|v| v.as_s().ok())
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or(VerificationReason::NotChecked);

        let last_check_at = item
            .get("last_check_at")
            .and_then(|v| v.as_n().ok())
            .and_then(|n| n.parse::<i64>().ok())
            .and_then(|ts| DateTime::from_timestamp_millis(ts));

        let next_check_at = item
            .get("next_check_at")
            .and_then(|v| v.as_n().ok())
            .and_then(|n| n.parse::<i64>().ok())
            .and_then(|ts| DateTime::from_timestamp_millis(ts));

        let created_at = item
            .get("created_at")
            .and_then(|v| v.as_n().ok())
            .and_then(|n| n.parse::<i64>().ok())
            .and_then(|ts| DateTime::from_timestamp_millis(ts))
            .unwrap_or_else(Utc::now);

        let txt_challenge_value = item
            .get("txt_challenge_value")
            .and_then(|v| v.as_s().ok())
            .cloned();

        let skip_dns_checks = item
            .get("skip_dns_checks")
            .and_then(|v| v.as_bool().ok())
            .copied()
            .unwrap_or(false);

        Ok(Domain {
            id,
            name,
            owner_id,
            status,
            verification_reason,
            last_check_at,
            next_check_at,
            created_at,
            txt_challenge_value,
            skip_dns_checks,
        })
    }
}

#[async_trait::async_trait()]
impl DomainStore for DynamoDomainStore {
    async fn store_domain(&self, domain: &Domain) -> Result<()> {
        let item = Self::domain_to_item(domain);

        self.client
            .put_item()
            .table_name(&self.domains_table)
            .set_item(Some(item))
            .condition_expression("attribute_not_exists(id)")
            .send()
            .await
            .map_err(|e| anyhow!("Failed to store domain: {}", e))?;

        Ok(())
    }

    async fn update_domain(&self, domain: &Domain) -> Result<()> {
        let item = Self::domain_to_item(domain);

        self.client
            .put_item()
            .table_name(&self.domains_table)
            .set_item(Some(item))
            .condition_expression("attribute_exists(id)")
            .send()
            .await
            .map_err(|e| anyhow!("Failed to update domain: {}", e))?;

        Ok(())
    }

    async fn delete_domain(&self, id: &str) -> Result<()> {
        self.client
            .delete_item()
            .table_name(&self.domains_table)
            .key("id", AttributeValue::S(id.to_string()))
            .send()
            .await
            .map_err(|e| anyhow!("Failed to delete domain: {}", e))?;

        Ok(())
    }

    async fn get_domain(&self, id: &str) -> Result<Option<Domain>> {
        let result = self
            .client
            .get_item()
            .table_name(&self.domains_table)
            .key("id", AttributeValue::S(id.to_string()))
            .send()
            .await
            .map_err(|e| anyhow!("Failed to get domain: {}", e))?;

        match result.item {
            Some(item) => Ok(Some(Self::item_to_domain(&item)?)),
            None => Ok(None),
        }
    }

    async fn get_domain_by_name(&self, name: &str, owner_id: &str) -> Result<Option<Domain>> {
        let owner_name = format!("{}#{}", owner_id, name.to_lowercase());

        let result = self
            .client
            .query()
            .table_name(&self.domains_table)
            .index_name("owner_name-index")
            .key_condition_expression("owner_name = :owner_name")
            .expression_attribute_values(":owner_name", AttributeValue::S(owner_name))
            .limit(1)
            .send()
            .await
            .map_err(|e| anyhow!("Failed to query domain by name: {}", e))?;

        match result.items {
            Some(items) if !items.is_empty() => Ok(Some(Self::item_to_domain(&items[0])?)),
            _ => Ok(None),
        }
    }

    async fn list_domains(
        &self,
        owner_id: Option<&str>,
        page: u32,
        page_size: u32,
    ) -> Result<(Vec<Domain>, u64)> {
        let mut domains = Vec::new();
        let mut exclusive_start_key = None;
        let skip = ((page - 1) * page_size) as usize;

        loop {
            let mut scan = self.client.scan().table_name(&self.domains_table);

            if let Some(oid) = owner_id {
                scan = scan
                    .filter_expression("owner_id = :owner_id")
                    .expression_attribute_values(":owner_id", AttributeValue::S(oid.to_string()));
            }

            if let Some(key) = exclusive_start_key.take() {
                scan = scan.set_exclusive_start_key(Some(key));
            }

            let result = scan.send().await.map_err(|e| anyhow!("Failed to scan domains: {}", e))?;

            if let Some(items) = &result.items {
                for item in items {
                    if let Ok(domain) = Self::item_to_domain(item) {
                        domains.push(domain);
                    }
                }
            }

            match result.last_evaluated_key {
                Some(key) => exclusive_start_key = Some(key),
                None => break,
            }
        }

        // Sort by name
        domains.sort_by(|a, b| a.name.cmp(&b.name));

        let total = domains.len() as u64;
        let page_domains: Vec<Domain> = domains
            .into_iter()
            .skip(skip)
            .take(page_size as usize)
            .collect();

        Ok((page_domains, total))
    }

    async fn get_domains_for_verification(
        &self,
        before: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<Domain>> {
        let before_millis = before.timestamp_millis();
        let mut domains = Vec::new();
        let mut exclusive_start_key = None;

        loop {
            let mut scan = self
                .client
                .scan()
                .table_name(&self.domains_table)
                .filter_expression(
                    "next_check_at <= :before OR attribute_not_exists(next_check_at)",
                )
                .expression_attribute_values(
                    ":before",
                    AttributeValue::N(before_millis.to_string()),
                );

            if let Some(key) = exclusive_start_key {
                scan = scan.set_exclusive_start_key(Some(key));
            }

            let result = scan
                .send()
                .await
                .map_err(|e| anyhow!("Failed to scan domains for verification: {}", e))?;

            if let Some(items) = result.items {
                for item in items {
                    if let Ok(domain) = Self::item_to_domain(&item) {
                        domains.push(domain);
                        if domains.len() >= limit {
                            return Ok(domains);
                        }
                    }
                }
            }

            if result.last_evaluated_key.is_none() {
                break;
            }
            exclusive_start_key = result.last_evaluated_key;
        }

        // Sort by next_check_at
        domains.sort_by(|a, b| {
            a.next_check_at
                .unwrap_or(DateTime::<Utc>::MIN_UTC)
                .cmp(&b.next_check_at.unwrap_or(DateTime::<Utc>::MIN_UTC))
        });

        domains.truncate(limit);
        Ok(domains)
    }

    async fn take_for_check(&self, id: &str, now: DateTime<Utc>, until: DateTime<Utc>) -> Result<Option<Domain>> {
        let taken = self
            .client
            .update_item()
            .table_name(&self.domains_table)
            .key("id", AttributeValue::S(id.to_string()))
            .update_expression("SET next_check_at = :until")
            .condition_expression(
                "attribute_exists(id) AND (next_check_at <= :now OR attribute_not_exists(next_check_at))",
            )
            .expression_attribute_values(":until", AttributeValue::N(until.timestamp_millis().to_string()))
            .expression_attribute_values(":now", AttributeValue::N(now.timestamp_millis().to_string()))
            .return_values(ReturnValue::AllNew)
            .send()
            .await;
        match taken {
            Ok(output) => output.attributes.as_ref().map(Self::item_to_domain).transpose(),
            Err(e) if e.as_service_error().is_some_and(|e| e.is_conditional_check_failed_exception()) => Ok(None),
            Err(e) => Err(anyhow!("Failed to take domain: {}", DisplayErrorContext(&e))),
        }
    }

    async fn finish_check(&self, checked: &Domain, taken_until: Option<DateTime<Utc>>) -> Result<bool> {
        let put = self.client.put_item().table_name(&self.domains_table).set_item(Some(Self::domain_to_item(checked)));
        let put = match taken_until {
            Some(until) => put
                .condition_expression("next_check_at = :until")
                .expression_attribute_values(":until", AttributeValue::N(until.timestamp_millis().to_string())),
            None => put.condition_expression("attribute_exists(id) AND attribute_not_exists(next_check_at)"),
        };
        match put.send().await {
            Ok(_) => Ok(true),
            Err(e) if e.as_service_error().is_some_and(|e| e.is_conditional_check_failed_exception()) => Ok(false),
            Err(e) => Err(anyhow!("Failed to store a check's result: {}", DisplayErrorContext(&e))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn domain() -> Domain {
        Domain {
            txt_challenge_value: Some("shortas-verify=0123456789abcdef0123456789abcdef".into()),
            skip_dns_checks: true,
            ..Domain::new("d1".into(), "example.com".into(), "o1".into())
        }
    }

    #[test]
    fn item_round_trips_new_fields() {
        let item = DynamoDomainStore::domain_to_item(&domain());
        let read = DynamoDomainStore::item_to_domain(&item).unwrap();
        assert_eq!(read.txt_challenge_value, domain().txt_challenge_value);
        assert!(read.skip_dns_checks);
    }

    #[test]
    fn item_without_new_fields_reads_defaults() {
        let mut item = DynamoDomainStore::domain_to_item(&domain());
        item.remove("txt_challenge_value");
        item.remove("skip_dns_checks");
        let read = DynamoDomainStore::item_to_domain(&item).unwrap();
        assert_eq!(read.txt_challenge_value, None);
        assert!(!read.skip_dns_checks);
    }
}

/// Against DynamoDB Local (`make aws-up`), with `TEST_DYNAMODB_URL` and any
/// AWS credentials and region set.
#[cfg(test)]
mod dynamo_tests {
    use super::*;
    use aws_sdk_dynamodb::types::{
        AttributeDefinition, BillingMode, GlobalSecondaryIndex, KeySchemaElement, KeyType, Projection, ProjectionType,
        ScalarAttributeType,
    };

    async fn store() -> DynamoDomainStore {
        let config = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .endpoint_url(std::env::var("TEST_DYNAMODB_URL").unwrap())
            .load()
            .await;
        let table = format!("domains-{}", uuid::Uuid::new_v4());
        let key = |name: &str| {
            KeySchemaElement::builder().attribute_name(name).key_type(KeyType::Hash).build().unwrap()
        };
        let client = Client::new(&config);
        let mut create = client
            .create_table()
            .table_name(&table)
            .billing_mode(BillingMode::PayPerRequest)
            .key_schema(key("id"));
        for name in ["id", "owner_name", "owner_id"] {
            create = create.attribute_definitions(
                AttributeDefinition::builder()
                    .attribute_name(name)
                    .attribute_type(ScalarAttributeType::S)
                    .build()
                    .unwrap(),
            );
        }
        for (index, name) in [("owner_name-index", "owner_name"), ("owner-index", "owner_id")] {
            create = create.global_secondary_indexes(
                GlobalSecondaryIndex::builder()
                    .index_name(index)
                    .key_schema(key(name))
                    .projection(Projection::builder().projection_type(ProjectionType::All).build())
                    .build()
                    .unwrap(),
            );
        }
        create.send().await.unwrap();
        DynamoDomainStore::new(&config, table)
    }

    fn domain(id: &str, name: &str, owner: &str) -> Domain {
        Domain::new(id.into(), name.into(), owner.into())
    }

    #[tokio::test]
    #[ignore = "needs DynamoDB"]
    async fn domains_are_stored_found_and_deleted() {
        let store = store().await;
        store.store_domain(&domain("1", "Go.Example.com", "a")).await.unwrap();
        store.store_domain(&domain("2", "b.example.com", "b")).await.unwrap();
        assert!(store.store_domain(&domain("1", "other.com", "a")).await.is_err(), "stored over another");
        assert!(store.update_domain(&domain("3", "other.com", "a")).await.is_err(), "updated a missing one");

        assert_eq!(store.get_domain_by_name("go.example.COM", "a").await.unwrap().unwrap().id, "1");
        assert!(store.get_domain_by_name("go.example.com", "b").await.unwrap().is_none());
        let mut verified = domain("1", "Go.Example.com", "a");
        verified.status = VerificationStatus::Verified;
        store.update_domain(&verified).await.unwrap();
        assert!(matches!(store.get_domain("1").await.unwrap().unwrap().status, VerificationStatus::Verified));

        let (all, total) = store.list_domains(None, 1, 1).await.unwrap();
        assert_eq!((all.len(), total), (1, 2));
        let (own, total) = store.list_domains(Some("b"), 1, 10).await.unwrap();
        assert_eq!((own[0].id.as_str(), total), ("2", 1));

        store.delete_domain("1").await.unwrap();
        assert!(store.get_domain("1").await.unwrap().is_none());
    }

    #[tokio::test]
    #[ignore = "needs DynamoDB"]
    async fn only_due_domains_are_verified() {
        let store = store().await;
        let now = Utc::now();
        let due = |id: &str, next: Option<DateTime<Utc>>| Domain { next_check_at: next, ..domain(id, id, "a") };
        store.store_domain(&due("due", Some(now - chrono::Duration::minutes(1)))).await.unwrap();
        store.store_domain(&due("never", None)).await.unwrap();
        store.store_domain(&due("later", Some(now + chrono::Duration::minutes(1)))).await.unwrap();
        let ids = |found: Vec<Domain>| found.into_iter().map(|d| d.id).collect::<Vec<_>>();
        assert_eq!(ids(store.get_domains_for_verification(now, 10).await.unwrap()), ["never", "due"]);
        assert_eq!(store.get_domains_for_verification(now, 1).await.unwrap().len(), 1);
    }

    #[tokio::test]
    #[ignore = "needs DynamoDB"]
    async fn one_of_several_copies_takes_a_due_domain() {
        crate::core::domain_store::tests::check_taking(&store().await).await;
    }
}
