use anyhow::Result;
use async_trait::async_trait;
use chrono::{SecondsFormat, Utc};
use mongodb::{
    bson::doc,
    options::ClientOptions,
    Client, Collection,
};
use std::time::Duration;

use crate::core::OrderStore;
use crate::model::{CertificateOrder, OrderStatus};
use crate::settings::MongodbSettings;

#[derive(Clone)]
pub struct MongodbOrderStore {
    collection: Collection<CertificateOrder>,
}

impl MongodbOrderStore {
    pub async fn new(settings: &MongodbSettings) -> Result<Self> {
        let mut client_options = ClientOptions::parse(&settings.uri).await?;

        client_options.min_pool_size = Some(5);
        client_options.max_pool_size = Some(20);
        client_options.max_idle_time = Some(Duration::from_secs(300));
        client_options.connect_timeout = Some(Duration::from_secs(5));

        let client = Client::with_options(client_options)?;
        let db = client.database(&settings.database);
        let collection = db.collection::<CertificateOrder>(&settings.orders_collection);

        Ok(Self { collection })
    }
}

#[async_trait]
impl OrderStore for MongodbOrderStore {
    async fn store_order(&self, order: &CertificateOrder) -> Result<()> {
        self.collection.insert_one(order).await?;
        Ok(())
    }

    async fn update_order(&self, order: &CertificateOrder) -> Result<()> {
        let filter = doc! { "order_id": &order.order_id };
        self.collection.replace_one(filter, order).await?;
        Ok(())
    }

    async fn get_order(&self, order_id: &str) -> Result<Option<CertificateOrder>> {
        let filter = doc! { "order_id": order_id };
        Ok(self.collection.find_one(filter).await?)
    }

    async fn get_due_orders(&self, status: OrderStatus, limit: usize) -> Result<Vec<CertificateOrder>> {
        use futures::TryStreamExt;

        let status_str = serde_json::to_string(&status)?;
        // Times are stored as text in this form, which sorts by time.
        let now = Utc::now().to_rfc3339_opts(SecondsFormat::AutoSi, true);
        let filter = doc! {
            "status": status_str.trim_matches('"'),
            "$or": [{ "next_retry_at": null }, { "next_retry_at": { "$lte": now } }],
        };

        let cursor = self.collection.find(filter).limit(limit as i64).await?;
        let orders: Vec<CertificateOrder> = cursor.try_collect().await?;

        Ok(orders)
    }

    async fn get_active_order_for_domain(&self, domain: &str) -> Result<Option<CertificateOrder>> {
        let filter = doc! {
            "domain": domain.to_lowercase(),
            "status": { "$nin": ["valid", "failed", "expired"] }
        };
        Ok(self.collection.find_one(filter).await?)
    }

    async fn delete_order(&self, order_id: &str) -> Result<()> {
        let filter = doc! { "order_id": order_id };
        self.collection.delete_one(filter).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    /// Needs `TEST_MONGODB_URL`.
    #[tokio::test]
    #[ignore = "needs MongoDB"]
    async fn waiting_orders_are_left_out_and_take_no_place() {
        let store = MongodbOrderStore::new(&MongodbSettings {
            uri: std::env::var("TEST_MONGODB_URL").unwrap(),
            database: "test".into(),
            orders_collection: format!("orders-{}", uuid::Uuid::new_v4()),
        })
        .await
        .unwrap();
        for (domain, minutes) in [("a", Some(5)), ("b", Some(5)), ("due", Some(-1)), ("new", None)] {
            let mut order = CertificateOrder::new(domain.into(), "u".into(), 3);
            order.next_retry_at = minutes.map(|m| Utc::now() + Duration::minutes(m));
            store.store_order(&order).await.unwrap();
        }
        let due = store.get_due_orders(OrderStatus::Pending, 2).await.unwrap();
        assert_eq!(due.iter().map(|o| o.domain.as_str()).collect::<Vec<_>>(), ["due", "new"]);
        assert!(store.get_due_orders(OrderStatus::ChallengeCreated, 2).await.unwrap().is_empty());
        assert!(store.get_active_order_for_domain("a").await.unwrap().is_some(), "waiting is still active");
    }
}
