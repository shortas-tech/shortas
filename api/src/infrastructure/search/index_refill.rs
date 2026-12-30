//! Fills the search index from the database when it is missing or incomplete,
//! such as after the search service lost its data.
//!
//! The index itself says whether it is complete, so that is lost together
//! with the data. Only the copy of the API that processes the outbox may do
//! this, in turns with the outbox's messages: a change made after a page was
//! read has its message processed after that page was written.

use std::{sync::Arc, time::Duration};

use anyhow::Context;
use tokio::{sync::Mutex, time::timeout};
use tracing::{info, warn};
use uuid::Uuid;

use super::{ElasticsearchService, IndexState};
use crate::domain::traits::RouteRepository;

const PAGE: i64 = 1000;
const QUERY_TIMEOUT: Duration = Duration::from_secs(10);

/// A refill that was begun and isn't finished.
struct Progress {
    /// Marks the index as being filled by this refill.
    id: Uuid,
    after: Uuid,
    routes: usize,
}

pub struct IndexRefill {
    search: Arc<ElasticsearchService>,
    routes: Arc<dyn RouteRepository>,
    progress: Mutex<Option<Progress>>,
}

impl IndexRefill {
    pub fn new(search: Arc<ElasticsearchService>, routes: Arc<dyn RouteRepository>) -> Self {
        Self { search, routes, progress: Mutex::new(None) }
    }

    /// Checks the index, or adds the next routes to it. Returns whether there
    /// is more to do. After an error, the next call continues.
    pub async fn step(&self) -> anyhow::Result<bool> {
        let mut progress = self.progress.lock().await;
        let Some(current) = progress.as_mut() else {
            let state = self.search.index_state().await?;
            if state == IndexState::Complete {
                return Ok(false);
            }
            let id = Uuid::new_v4();
            self.search.begin_refill(id, state == IndexState::Missing).await?;
            warn!("The search index is missing or incomplete, filling it from the database");
            *progress = Some(Progress { id, after: Uuid::nil(), routes: 0 });
            return Ok(true);
        };

        let page = timeout(QUERY_TIMEOUT, self.routes.list_after(current.after, PAGE))
            .await
            .context("PostgreSQL did not answer")??;
        if let Some(last) = page.last() {
            self.search.bulk_index(&page).await?;
            current.after = last.id;
            current.routes += page.len();
            return Ok(true);
        }

        // Otherwise the index was lost meanwhile, or another copy has begun.
        let (id, routes) = (current.id, current.routes);
        let ours = self.search.index_state().await? == IndexState::Filling(id);
        if ours {
            self.search.finish_refill().await?;
            info!("Filled the search index with {routes} routes");
        } else {
            warn!("The search index changed while it was being filled, checking it again");
        }
        *progress = None;
        Ok(!ours)
    }
}

/// Against the servers at `TEST_SEARCH_URL` and `TEST_DATABASE_URL`.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::{Route, RouteProperties};
    use crate::domain::traits::MockRouteRepository;
    use crate::infrastructure::search::elasticsearch_service::tests::{delete_index, refresh, service};

    fn routes(count: usize, workspace: Uuid) -> Vec<Route> {
        let mut routes: Vec<Route> = (0..count)
            .map(|n| {
                let properties = RouteProperties { workspace_id: workspace, ..Default::default() };
                Route::new("main".into(), format!("spring{n}"), Some("https://example.com/spring".into()), properties)
            })
            .collect();
        routes.sort_by_key(|route| route.id);
        routes
    }

    fn refill(search: &Arc<ElasticsearchService>, routes: Vec<Route>) -> IndexRefill {
        let mut repo = MockRouteRepository::new();
        repo.expect_list_after().returning(move |after, limit| {
            Ok(routes.iter().filter(|route| route.id > after).take(limit as usize).cloned().collect())
        });
        IndexRefill::new(search.clone(), Arc::new(repo))
    }

    async fn finish(refill: &IndexRefill) {
        while refill.step().await.unwrap() {}
    }

    async fn found(search: &ElasticsearchService, workspace: Uuid) -> i64 {
        refresh(search).await;
        search.search("spring", workspace, 1, 1).await.unwrap().total_count
    }

    #[tokio::test]
    #[ignore = "needs Elasticsearch or OpenSearch"]
    async fn a_missing_index_is_filled_once() {
        let (search, workspace) = (Arc::new(service()), Uuid::new_v4());
        let refill = refill(&search, routes(1500, workspace));
        finish(&refill).await;
        assert_eq!(found(&search, workspace).await, 1500);
        assert_eq!(search.index_state().await.unwrap(), IndexState::Complete);

        // Routes that are indexed later don't make it incomplete.
        search.index_route(&routes(1, workspace)[0]).await.unwrap();
        assert!(!refill.step().await.unwrap());
        assert!(refill.progress.lock().await.is_none());
        delete_index(&search).await;
    }

    #[tokio::test]
    #[ignore = "needs Elasticsearch or OpenSearch"]
    async fn an_index_that_a_changed_route_created_is_filled() {
        let (search, workspace) = (Arc::new(service()), Uuid::new_v4());
        let all = routes(10, workspace);
        search.index_route(&all[3]).await.unwrap();
        finish(&refill(&search, all)).await;
        assert_eq!(found(&search, workspace).await, 10);
        delete_index(&search).await;
    }

    #[tokio::test]
    #[ignore = "needs Elasticsearch or OpenSearch"]
    async fn an_index_lost_while_it_is_filled_is_filled_again() {
        let (search, workspace) = (Arc::new(service()), Uuid::new_v4());
        let refill = refill(&search, routes(2500, workspace));
        for _ in 0..3 {
            assert!(refill.step().await.unwrap());
        }
        delete_index(&search).await;
        finish(&refill).await;
        assert_eq!(found(&search, workspace).await, 2500);
        delete_index(&search).await;
    }

    #[tokio::test]
    #[ignore = "needs Elasticsearch or OpenSearch"]
    async fn a_refill_that_was_cut_off_is_repeated_by_the_next_copy() {
        let (search, workspace) = (Arc::new(service()), Uuid::new_v4());
        let all = routes(2500, workspace);
        let (first, second) = (refill(&search, all.clone()), refill(&search, all));
        for _ in 0..2 {
            assert!(first.step().await.unwrap());
        }
        finish(&second).await;
        assert_eq!(found(&search, workspace).await, 2500);
        // The first one goes on where it was, and sees that it is done.
        finish(&first).await;
        assert_eq!(search.index_state().await.unwrap(), IndexState::Complete);
        delete_index(&search).await;
    }

    #[tokio::test]
    #[ignore = "needs Elasticsearch or OpenSearch"]
    async fn a_link_that_looks_like_a_date_refuses_no_others() {
        let (search, workspace) = (Arc::new(service()), Uuid::new_v4());
        let mut all = routes(2, workspace);
        all[0].link = "2026-12-30".into();
        finish(&refill(&search, all)).await;
        assert_eq!(found(&search, workspace).await, 2);
        delete_index(&search).await;
    }

    #[tokio::test]
    async fn an_unavailable_search_service_is_an_error() {
        let settings = crate::settings::ElasticsearchSettings { url: "http://127.0.0.1:1".into(), routes_index: "r".into() };
        let search = Arc::new(ElasticsearchService::new(&settings).unwrap());
        assert!(refill(&search, Vec::new()).step().await.is_err());
    }
}
