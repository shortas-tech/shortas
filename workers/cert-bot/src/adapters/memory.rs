//! An order store for tests.

use anyhow::Result;
use std::sync::Mutex;

use crate::core::OrderStore;
use crate::model::{CertificateOrder, OrderStatus};

#[derive(Default)]
pub struct MemoryOrderStore(pub Mutex<Vec<CertificateOrder>>);

#[async_trait::async_trait]
impl OrderStore for MemoryOrderStore {
    async fn store_order(&self, order: &CertificateOrder) -> Result<()> {
        self.0.lock().unwrap().push(order.clone());
        Ok(())
    }

    async fn update_order(&self, order: &CertificateOrder) -> Result<()> {
        for stored in self.0.lock().unwrap().iter_mut().filter(|o| o.order_id == order.order_id) {
            *stored = order.clone();
        }
        Ok(())
    }

    async fn get_order(&self, order_id: &str) -> Result<Option<CertificateOrder>> {
        Ok(self.0.lock().unwrap().iter().find(|o| o.order_id == order_id).cloned())
    }

    async fn get_due_orders(&self, status: OrderStatus, limit: usize) -> Result<Vec<CertificateOrder>> {
        let now = chrono::Utc::now();
        let due = |o: &&CertificateOrder| o.status == status && o.next_retry_at.is_none_or(|at| at <= now);
        Ok(self.0.lock().unwrap().iter().filter(due).take(limit).cloned().collect())
    }

    async fn get_active_order_for_domain(&self, domain: &str) -> Result<Option<CertificateOrder>> {
        let over = [OrderStatus::Valid, OrderStatus::Failed, OrderStatus::Expired];
        Ok(self.0.lock().unwrap().iter().find(|o| o.domain == domain && !over.contains(&o.status)).cloned())
    }

    async fn delete_order(&self, order_id: &str) -> Result<()> {
        self.0.lock().unwrap().retain(|o| o.order_id != order_id);
        Ok(())
    }
}
