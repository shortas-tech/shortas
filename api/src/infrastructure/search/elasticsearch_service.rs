//! Elasticsearch service for route full-text search.

use elasticsearch::{
    http::{response::Response, transport::Transport, StatusCode}, DeleteParts, Elasticsearch, IndexParts, SearchParts,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::domain::entities::Route;
use crate::settings::ElasticsearchSettings;

/// Elasticsearch search service.
pub struct ElasticsearchService {
    client: Elasticsearch,
    routes_index: String,
}

/// Route document for Elasticsearch indexing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteDocument {
    pub id: String,
    pub link: String,
    pub dest: Option<String>,
    pub domain_id: Option<String>,
    pub owner_id: Option<String>,
    pub workspace_id: Option<String>,
    pub tags: Vec<String>,
    pub status: String,
    pub created_at: Option<String>,
}

impl From<&Route> for RouteDocument {
    fn from(route: &Route) -> Self {
        Self {
            id: route.id.to_string(),
            link: route.link.clone(),
            dest: route.dest.clone(),
            domain_id: route.domain_id.map(|d| d.to_string()),
            owner_id: route.properties.owner_id.clone(),
            workspace_id: route.properties.workspace_id.clone(),
            tags: route.properties.tags.clone().unwrap_or_default(),
            status: route.status.as_str().to_string(),
            created_at: None,
        }
    }
}

/// `response`, or an error with the status and the reason if it was refused.
async fn accepted(response: Response) -> anyhow::Result<Response> {
    let status = response.status_code();
    if status.is_success() {
        return Ok(response);
    }
    let reason: String = response.text().await.unwrap_or_default().chars().take(500).collect();
    anyhow::bail!("the search service answered {status}: {reason}")
}

/// Search result.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub route_ids: Vec<Uuid>,
    pub total_count: i64,
}

impl ElasticsearchService {
    /// Create a new Elasticsearch service.
    pub fn new(settings: &ElasticsearchSettings) -> anyhow::Result<Self> {
        let transport = Transport::single_node(&settings.url)?;
        let client = Elasticsearch::new(transport);

        Ok(Self {
            client,
            routes_index: settings.routes_index.clone(),
        })
    }

    /// Index a route.
    pub async fn index_route(&self, route: &Route) -> anyhow::Result<()> {
        let doc = RouteDocument::from(route);

        let response = self
            .client
            .index(IndexParts::IndexId(&self.routes_index, &doc.id))
            .body(&doc)
            .send()
            .await?;
        accepted(response).await?;

        Ok(())
    }

    /// Delete a route from the index.
    pub async fn delete_route(&self, route_id: Uuid) -> anyhow::Result<()> {
        let response = self
            .client
            .delete(DeleteParts::IndexId(&self.routes_index, &route_id.to_string()))
            .send()
            .await?;
        // Not indexed, or deleted already.
        if response.status_code() != StatusCode::NOT_FOUND {
            accepted(response).await?;
        }

        Ok(())
    }

    /// Search routes by query.
    pub async fn search(
        &self,
        query: &str,
        owner_id: Option<&str>,
        workspace_id: Option<&str>,
        page: i32,
        page_size: i32,
    ) -> anyhow::Result<SearchResult> {
        let from = (page - 1) * page_size;

        // Build query with filters
        let mut must = vec![json!({
            "multi_match": {
                "query": query,
                "fields": ["link^3", "dest^2", "tags"],
                "fuzziness": "AUTO"
            }
        })];

        // IDs are indexed as text, split at their hyphens, and as a whole in
        // `keyword`.
        if let Some(oid) = owner_id {
            must.push(json!({ "term": { "owner_id.keyword": oid } }));
        }

        if let Some(wid) = workspace_id {
            must.push(json!({ "term": { "workspace_id.keyword": wid } }));
        }

        let search_body = json!({
            "query": {
                "bool": {
                    "must": must
                }
            },
            "from": from,
            "size": page_size,
            "sort": [
                { "_score": "desc" },
                // No route has one yet, which would otherwise be an error.
                { "created_at": { "order": "desc", "unmapped_type": "date" } }
            ]
        });

        let response = self
            .client
            .search(SearchParts::Index(&[&self.routes_index]))
            // The first indexed route creates the index.
            .ignore_unavailable(true)
            .body(search_body)
            .send()
            .await?;

        let response_body = accepted(response).await?.json::<serde_json::Value>().await?;

        let total_count = response_body["hits"]["total"]["value"]
            .as_i64()
            .unwrap_or(0);

        let route_ids: Vec<Uuid> = response_body["hits"]["hits"]
            .as_array()
            .map(|hits| {
                hits.iter()
                    .filter_map(|hit| {
                        hit["_id"]
                            .as_str()
                            .and_then(|id| Uuid::parse_str(id).ok())
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(SearchResult {
            route_ids,
            total_count,
        })
    }

    /// Bulk index routes.
    pub async fn bulk_index(&self, routes: &[Route]) -> anyhow::Result<()> {
        if routes.is_empty() {
            return Ok(());
        }

        let mut body: Vec<serde_json::Value> = Vec::with_capacity(routes.len() * 2);

        for route in routes {
            let doc = RouteDocument::from(route);
            body.push(json!({ "index": { "_index": &self.routes_index, "_id": &doc.id } }));
            body.push(serde_json::to_value(&doc)?);
        }

        let body_str: String = body
            .iter()
            .map(|v| serde_json::to_string(v).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";

        let response = self
            .client
            .bulk(elasticsearch::BulkParts::None)
            .body(vec![body_str])
            .send()
            .await?;
        let result = accepted(response).await?.json::<serde_json::Value>().await?;
        // Refused routes don't make the whole request fail.
        if result["errors"].as_bool() == Some(true) {
            let refused = result["items"].as_array().into_iter().flatten().find(|i| !i["index"]["error"].is_null());
            anyhow::bail!("the search service refused routes, such as {}", refused.unwrap_or(&result["items"]));
        }

        Ok(())
    }

    /// Check if Elasticsearch is available.
    pub async fn health_check(&self) -> anyhow::Result<bool> {
        let response = self.client.ping().send().await?;
        Ok(response.status_code().is_success())
    }
}

/// Against the server at `TEST_SEARCH_URL`: OpenSearch (`make aws-up`,
/// `http://localhost:9210`) or Elasticsearch (`http://localhost:9200` in the
/// local stack).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::RouteProperties;

    fn service() -> ElasticsearchService {
        ElasticsearchService::new(&ElasticsearchSettings {
            url: std::env::var("TEST_SEARCH_URL").unwrap(),
            routes_index: format!("test-routes-{}", Uuid::new_v4()),
        })
        .unwrap()
    }

    async fn refresh(service: &ElasticsearchService) {
        let index = [service.routes_index.as_str()];
        let refresh = elasticsearch::indices::IndicesRefreshParts::Index(&index);
        service.client.indices().refresh(refresh).send().await.unwrap().error_for_status_code().unwrap();
    }

    async fn delete_index(service: &ElasticsearchService) {
        let index = [service.routes_index.as_str()];
        let delete = elasticsearch::indices::IndicesDeleteParts::Index(&index);
        service.client.indices().delete(delete).send().await.unwrap().error_for_status_code().unwrap();
    }

    fn route(link: &str, dest: &str, owner: &str, workspace: Uuid) -> Route {
        let properties = RouteProperties {
            owner_id: Some(owner.into()),
            workspace_id: Some(workspace.to_string()),
            ..Default::default()
        };
        Route::new("main".into(), link.into(), Some(dest.into()), properties)
    }

    #[tokio::test]
    #[ignore = "needs Elasticsearch or OpenSearch"]
    async fn routes_are_indexed_searched_and_deleted() {
        let service = service();
        let (ours, theirs, owner) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4().to_string());
        let workspace = ours.to_string();

        // Before anything was indexed, there is nothing to find.
        assert_eq!(service.search("spring", None, Some(&workspace), 1, 20).await.unwrap().total_count, 0);

        let sale = route("/sale", "https://example.com/spring-sale", &owner, ours);
        let other = route("/other", "https://example.com/autumn", &owner, ours);
        let foreign = route("/sale", "https://example.com/spring-sale", "someone", theirs);
        for route in [&sale, &other, &foreign] {
            service.index_route(route).await.unwrap();
        }
        refresh(&service).await;
        for (owner, workspace) in [(None, Some(workspace.as_str())), (Some(owner.as_str()), None)] {
            let found = service.search("spring", owner, workspace, 1, 20).await.unwrap();
            assert_eq!((found.route_ids, found.total_count), (vec![sale.id], 1), "{owner:?} {workspace:?}");
        }

        service.delete_route(sale.id).await.unwrap();
        // Deleted already, such as when the event is handled twice.
        service.delete_route(sale.id).await.unwrap();
        refresh(&service).await;
        assert_eq!(service.search("spring", None, Some(&workspace), 1, 20).await.unwrap().total_count, 0);

        service.bulk_index(&[sale.clone(), other]).await.unwrap();
        refresh(&service).await;
        assert_eq!(service.search("spring", None, Some(&workspace), 1, 20).await.unwrap().route_ids, [sale.id]);
        // Past the last page that can be asked for.
        let refused = service.search("spring", None, None, 1_000, 100).await.unwrap_err();
        assert!(refused.to_string().contains("400"), "{refused}");
        delete_index(&service).await;
    }

    #[tokio::test]
    #[ignore = "needs Elasticsearch or OpenSearch"]
    async fn a_refused_request_is_an_error() {
        let mut service = service();
        // Index names must be lowercase.
        service.routes_index = "Refused".into();
        let route = route("/a", "https://example.com/", "a", Uuid::new_v4());
        assert!(service.index_route(&route).await.unwrap_err().to_string().contains("400"));
        assert!(service.bulk_index(&[route]).await.is_err());
    }
}
