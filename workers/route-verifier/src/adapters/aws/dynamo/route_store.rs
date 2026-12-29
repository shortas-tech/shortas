use std::collections::HashMap;

use anyhow::{anyhow, Context, Result};
use aws_config::SdkConfig;
use aws_sdk_dynamodb::{
    error::DisplayErrorContext, operation::update_item::builders::UpdateItemFluentBuilder, types::{AttributeValue, ReturnValue},
    Client,
};
use chrono::{DateTime, Utc};

use crate::core::RouteStore;
use crate::model::RouteToVerify;

#[derive(Clone, Debug)]
pub struct DynamoRouteStore {
    client: Client,
    routes_table: String,
}

impl DynamoRouteStore {
    pub fn new(sdk_config: &SdkConfig, routes_table: String) -> Self {
        Self {
            routes_table,
            client: Client::new(sdk_config),
        }
    }

    /// Updates a route unless it is gone: without the condition, DynamoDB
    /// would create an item with only the updated fields.
    async fn update_existing(&self, update: UpdateItemFluentBuilder) -> Result<()> {
        let updated =
            update.table_name(&self.routes_table).condition_expression("attribute_exists(id)").send().await;
        match updated {
            Ok(_) => Ok(()),
            Err(e) if e.as_service_error().is_some_and(|e| e.is_conditional_check_failed_exception()) => Ok(()),
            Err(e) => Err(anyhow!("{}", DisplayErrorContext(&e))),
        }
    }

    fn route_to_item(route: &RouteToVerify) -> HashMap<String, AttributeValue> {
        let mut item = HashMap::new();
        item.insert("id".to_string(), AttributeValue::S(route.id.clone()));
        item.insert("link".to_string(), AttributeValue::S(route.link.clone()));

        let destinations: Vec<AttributeValue> = route
            .destinations
            .iter()
            .map(|d| AttributeValue::S(d.clone()))
            .collect();
        item.insert("destinations".to_string(), AttributeValue::L(destinations));

        if let Some(owner_id) = &route.owner_id {
            item.insert("owner_id".to_string(), AttributeValue::S(owner_id.clone()));
        }
        if let Some(workspace_id) = &route.workspace_id {
            item.insert(
                "workspace_id".to_string(),
                AttributeValue::S(workspace_id.clone()),
            );
        }
        item.insert("status".to_string(), AttributeValue::S(route.status.clone()));
        if let Some(reason) = &route.blocked_reason {
            item.insert("blocked_reason".to_string(), AttributeValue::S(reason.clone()));
        }
        if let Some(last_check) = route.last_safety_check {
            item.insert(
                "last_safety_check".to_string(),
                AttributeValue::N(last_check.to_string()),
            );
        }
        if let Some(next_check) = route.next_safety_check {
            item.insert(
                "next_safety_check".to_string(),
                AttributeValue::N(next_check.to_string()),
            );
        }
        item
    }

    fn item_to_route(item: &HashMap<String, AttributeValue>) -> Result<RouteToVerify> {
        let id = item
            .get("id")
            .and_then(|v| v.as_s().ok())
            .ok_or_else(|| anyhow!("Missing id"))?
            .clone();

        let link = item
            .get("link")
            .and_then(|v| v.as_s().ok())
            .ok_or_else(|| anyhow!("Missing link"))?
            .clone();

        let destinations = item
            .get("destinations")
            .and_then(|v| v.as_l().ok())
            .map(|list| {
                list.iter()
                    .filter_map(|v| v.as_s().ok().map(|s| s.clone()))
                    .collect()
            })
            .unwrap_or_default();

        let owner_id = item
            .get("owner_id")
            .and_then(|v| v.as_s().ok())
            .map(|s| s.clone());

        let workspace_id = item
            .get("workspace_id")
            .and_then(|v| v.as_s().ok())
            .map(|s| s.clone());

        let status = item
            .get("status")
            .and_then(|v| v.as_s().ok())
            .map(|s| s.clone())
            .unwrap_or_else(|| "Active".to_string());

        let blocked_reason = item
            .get("blocked_reason")
            .and_then(|v| v.as_s().ok())
            .map(|s| s.clone());

        let last_safety_check = item
            .get("last_safety_check")
            .and_then(|v| v.as_n().ok())
            .and_then(|n| n.parse::<i64>().ok());

        let next_safety_check = item
            .get("next_safety_check")
            .and_then(|v| v.as_n().ok())
            .and_then(|n| n.parse::<i64>().ok());

        Ok(RouteToVerify {
            id,
            link,
            destinations,
            owner_id,
            workspace_id,
            status,
            blocked_reason,
            last_safety_check,
            next_safety_check,
        })
    }
}

#[async_trait::async_trait]
impl RouteStore for DynamoRouteStore {
    async fn store_route(&self, route: &RouteToVerify) -> Result<()> {
        let item = Self::route_to_item(route);

        self.client
            .put_item()
            .table_name(&self.routes_table)
            .set_item(Some(item))
            .send()
            .await
            .map_err(|e| anyhow!("Failed to store route: {}", e))?;

        Ok(())
    }

    async fn update_route(&self, route: &RouteToVerify) -> Result<()> {
        let destinations = route.destinations.iter().map(|d| AttributeValue::S(d.clone())).collect();
        let mut set = "SET link = :link, destinations = :destinations".to_string();
        let mut remove = Vec::new();
        let mut update = self
            .client
            .update_item()
            .key("id", AttributeValue::S(route.id.clone()))
            .expression_attribute_values(":link", AttributeValue::S(route.link.clone()))
            .expression_attribute_values(":destinations", AttributeValue::L(destinations));
        // Removed rather than set to null, which an index key can't be.
        for (name, value) in [("owner_id", &route.owner_id), ("workspace_id", &route.workspace_id)] {
            match value {
                Some(value) => {
                    set.push_str(&format!(", {name} = :{name}"));
                    update =
                        update.expression_attribute_values(format!(":{name}"), AttributeValue::S(value.clone()));
                }
                None => remove.push(name),
            }
        }
        if !remove.is_empty() {
            set.push_str(&format!(" REMOVE {}", remove.join(", ")));
        }
        self.update_existing(update.update_expression(set)).await.context("Failed to update route")
    }

    async fn delete_route(&self, id: &str) -> Result<()> {
        self.client
            .delete_item()
            .table_name(&self.routes_table)
            .key("id", AttributeValue::S(id.to_string()))
            .send()
            .await
            .map_err(|e| anyhow!("Failed to delete route: {}", e))?;

        Ok(())
    }

    async fn get_route(&self, id: &str) -> Result<Option<RouteToVerify>> {
        let result = self
            .client
            .get_item()
            .table_name(&self.routes_table)
            .key("id", AttributeValue::S(id.to_string()))
            .send()
            .await
            .map_err(|e| anyhow!("Failed to get route: {}", e))?;

        match result.item {
            Some(item) => Ok(Some(Self::item_to_route(&item)?)),
            None => Ok(None),
        }
    }

    async fn list_routes(
        &self,
        owner_id: Option<&str>,
        page: u32,
        page_size: u32,
    ) -> Result<(Vec<RouteToVerify>, u64)> {
        let mut routes = Vec::new();
        let mut exclusive_start_key = None;
        let skip = ((page - 1) * page_size) as usize;

        loop {
            let mut scan = self.client.scan().table_name(&self.routes_table);

            if let Some(oid) = owner_id {
                scan = scan
                    .filter_expression("owner_id = :owner_id")
                    .expression_attribute_values(":owner_id", AttributeValue::S(oid.to_string()));
            }

            if let Some(key) = exclusive_start_key {
                scan = scan.set_exclusive_start_key(Some(key));
            }

            let result = scan
                .send()
                .await
                .map_err(|e| anyhow!("Failed to scan routes: {}", e))?;

            if let Some(items) = result.items {
                for item in items {
                    if let Ok(route) = Self::item_to_route(&item) {
                        routes.push(route);
                    }
                }
            }

            if result.last_evaluated_key.is_none() {
                break;
            }
            exclusive_start_key = result.last_evaluated_key;
        }

        // Sort by link
        routes.sort_by(|a, b| a.link.cmp(&b.link));

        let total = routes.len() as u64;
        let page_routes: Vec<RouteToVerify> = routes
            .into_iter()
            .skip(skip)
            .take(page_size as usize)
            .collect();

        Ok((page_routes, total))
    }

    async fn get_routes_for_verification(
        &self,
        before: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<RouteToVerify>> {
        let before_millis = before.timestamp_millis();
        let mut routes = Vec::new();
        let mut exclusive_start_key = None;

        loop {
            let mut scan = self
                .client
                .scan()
                .table_name(&self.routes_table)
                .filter_expression(
                    "(next_safety_check <= :before OR attribute_not_exists(next_safety_check)) AND size(destinations) > :zero",
                )
                .expression_attribute_values(
                    ":before",
                    AttributeValue::N(before_millis.to_string()),
                )
                .expression_attribute_values(":zero", AttributeValue::N("0".to_string()));

            if let Some(key) = exclusive_start_key {
                scan = scan.set_exclusive_start_key(Some(key));
            }

            let result = scan
                .send()
                .await
                .map_err(|e| anyhow!("Failed to scan routes for verification: {}", e))?;

            if let Some(items) = result.items {
                for item in items {
                    if let Ok(route) = Self::item_to_route(&item) {
                        routes.push(route);
                        if routes.len() >= limit {
                            // Sort by next_safety_check before returning
                            routes.sort_by(|a, b| {
                                a.next_safety_check
                                    .unwrap_or(i64::MIN)
                                    .cmp(&b.next_safety_check.unwrap_or(i64::MIN))
                            });
                            routes.truncate(limit);
                            return Ok(routes);
                        }
                    }
                }
            }

            if result.last_evaluated_key.is_none() {
                break;
            }
            exclusive_start_key = result.last_evaluated_key;
        }

        // Sort by next_safety_check
        routes.sort_by(|a, b| {
            a.next_safety_check
                .unwrap_or(i64::MIN)
                .cmp(&b.next_safety_check.unwrap_or(i64::MIN))
        });

        routes.truncate(limit);
        Ok(routes)
    }

    async fn take_for_check(
        &self,
        route_id: &str,
        now: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<Option<RouteToVerify>> {
        let taken = self
            .client
            .update_item()
            .table_name(&self.routes_table)
            .key("id", AttributeValue::S(route_id.to_string()))
            .update_expression("SET next_safety_check = :until")
            .condition_expression(
                "attribute_exists(id) AND (next_safety_check <= :now OR attribute_not_exists(next_safety_check))",
            )
            .expression_attribute_values(":until", AttributeValue::N(until.timestamp_millis().to_string()))
            .expression_attribute_values(":now", AttributeValue::N(now.timestamp_millis().to_string()))
            .return_values(ReturnValue::AllNew)
            .send()
            .await;
        match taken {
            Ok(output) => output.attributes.as_ref().map(Self::item_to_route).transpose(),
            Err(e) if e.as_service_error().is_some_and(|e| e.is_conditional_check_failed_exception()) => Ok(None),
            Err(e) => Err(anyhow!("Failed to take route: {}", DisplayErrorContext(&e))),
        }
    }

    async fn update_safety_check_timestamps(
        &self,
        route_id: &str,
        last_check: DateTime<Utc>,
        next_check: DateTime<Utc>,
    ) -> Result<()> {
        let update = self
            .client
            .update_item()
            .key("id", AttributeValue::S(route_id.to_string()))
            .update_expression(
                "SET last_safety_check = :last_check, next_safety_check = :next_check",
            )
            .expression_attribute_values(
                ":last_check",
                AttributeValue::N(last_check.timestamp_millis().to_string()),
            )
            .expression_attribute_values(
                ":next_check",
                AttributeValue::N(next_check.timestamp_millis().to_string()),
            );
        self.update_existing(update).await.context("Failed to update safety check timestamps")
    }

    async fn postpone_safety_check(&self, route_id: &str, next_check: DateTime<Utc>) -> Result<()> {
        let update = self
            .client
            .update_item()
            .key("id", AttributeValue::S(route_id.to_string()))
            .update_expression("SET next_safety_check = :next_check")
            .expression_attribute_values(
                ":next_check",
                AttributeValue::N(next_check.timestamp_millis().to_string()),
            );
        self.update_existing(update).await.context("Failed to postpone safety check")
    }

    async fn update_route_status(
        &self,
        route_id: &str,
        status: &str,
        blocked_reason: Option<&str>,
    ) -> Result<()> {
        let mut update_expr = "SET #status = :status".to_string();
        let mut expr_attr_names = HashMap::new();
        expr_attr_names.insert("#status".to_string(), "status".to_string());

        let mut builder = self
            .client
            .update_item()
            .key("id", AttributeValue::S(route_id.to_string()))
            .expression_attribute_values(":status", AttributeValue::S(status.to_string()));

        if let Some(reason) = blocked_reason {
            update_expr.push_str(", blocked_reason = :blocked_reason");
            builder =
                builder.expression_attribute_values(":blocked_reason", AttributeValue::S(reason.to_string()));
        } else {
            update_expr.push_str(" REMOVE blocked_reason");
        }

        let update =
            builder.update_expression(update_expr).set_expression_attribute_names(Some(expr_attr_names));
        self.update_existing(update).await.context("Failed to update route status")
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

    async fn store() -> DynamoRouteStore {
        let config = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .endpoint_url(std::env::var("TEST_DYNAMODB_URL").unwrap())
            .load()
            .await;
        let table = format!("routes-to-verify-{}", uuid::Uuid::new_v4());
        let key = |name: &str| {
            KeySchemaElement::builder().attribute_name(name).key_type(KeyType::Hash).build().unwrap()
        };
        let client = Client::new(&config);
        let mut create = client
            .create_table()
            .table_name(&table)
            .billing_mode(BillingMode::PayPerRequest)
            .key_schema(key("id"));
        for name in ["id", "owner_id"] {
            create = create.attribute_definitions(
                AttributeDefinition::builder()
                    .attribute_name(name)
                    .attribute_type(ScalarAttributeType::S)
                    .build()
                    .unwrap(),
            );
        }
        create = create.global_secondary_indexes(
            GlobalSecondaryIndex::builder()
                .index_name("owner-index")
                .key_schema(key("owner_id"))
                .projection(Projection::builder().projection_type(ProjectionType::All).build())
                .build()
                .unwrap(),
        );
        create.send().await.unwrap();
        DynamoRouteStore::new(&config, table)
    }

    fn route(id: &str, owner: Option<&str>) -> RouteToVerify {
        let destinations = vec!["https://example.com/".into()];
        RouteToVerify::new(id.into(), format!("e.com/{id}"), destinations, owner.map(Into::into), None)
    }

    #[tokio::test]
    #[ignore = "needs DynamoDB"]
    async fn routes_are_stored_updated_and_deleted() {
        let store = store().await;
        store.store_route(&route("1", Some("a"))).await.unwrap();
        store.store_route(&route("2", None)).await.unwrap();

        store.update_route_status("1", "Blocked", Some("MALWARE")).await.unwrap();
        let found = store.get_route("1").await.unwrap().unwrap();
        assert_eq!((found.status.as_str(), found.blocked_reason.as_deref()), ("Blocked", Some("MALWARE")));
        // Changing the route keeps its status, and may take its owner away.
        let changed = RouteToVerify { link: "e.com/new".into(), ..route("1", None) };
        store.update_route(&changed).await.unwrap();
        let found = store.get_route("1").await.unwrap().unwrap();
        assert_eq!((found.link.as_str(), found.owner_id, found.status.as_str()), ("e.com/new", None, "Blocked"));
        store.update_route_status("1", "Active", None).await.unwrap();
        assert_eq!(store.get_route("1").await.unwrap().unwrap().blocked_reason, None);

        let (page, total) = store.list_routes(None, 2, 1).await.unwrap();
        assert_eq!((page.len(), total), (1, 2));
        store.delete_route("1").await.unwrap();
        assert!(store.get_route("1").await.unwrap().is_none());
    }

    #[tokio::test]
    #[ignore = "needs DynamoDB"]
    async fn only_due_routes_with_destinations_are_checked() {
        let store = store().await;
        let now = Utc::now();
        for id in ["new", "due", "later"] {
            store.store_route(&route(id, Some("a"))).await.unwrap();
        }
        store.store_route(&RouteToVerify { destinations: vec![], ..route("empty", None) }).await.unwrap();
        store.update_safety_check_timestamps("due", now, now - chrono::Duration::minutes(1)).await.unwrap();
        store.postpone_safety_check("later", now + chrono::Duration::minutes(1)).await.unwrap();
        let mut found: Vec<_> =
            store.get_routes_for_verification(now, 10).await.unwrap().into_iter().map(|r| r.id).collect();
        found.sort();
        assert_eq!(found, ["due", "new"]);
    }

    /// A check may end after its route was deleted, as in MongoDB.
    #[tokio::test]
    #[ignore = "needs DynamoDB"]
    async fn updating_a_deleted_route_does_not_bring_it_back() {
        let store = store().await;
        let now = Utc::now();
        store.update_route(&route("1", Some("a"))).await.unwrap();
        store.update_route_status("1", "Blocked", Some("MALWARE")).await.unwrap();
        store.update_safety_check_timestamps("1", now, now).await.unwrap();
        store.postpone_safety_check("1", now).await.unwrap();
        let items = store.client.scan().table_name(&store.routes_table).send().await.unwrap();
        assert_eq!(items.count(), 0);
    }

    #[tokio::test]
    #[ignore = "needs DynamoDB"]
    async fn one_of_several_copies_takes_a_due_route() {
        crate::test_support::check_taking(&store().await).await;
    }
}
