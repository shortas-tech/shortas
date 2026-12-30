//! Processes outbox messages one after another, in one copy of the API.

use std::{future::Future, time::Duration};

use anyhow::Context;
use async_trait::async_trait;
use shortas_common::shutdown::CancellationToken;
use sqlx::postgres::PgConnectOptions;
use tokio::time::{interval, timeout, Instant};
use tracing::{error, info};

use super::outbox_lock::{OutboxLock, RETRY};
use crate::domain::entities::{OutboxMessage, Result};
use crate::domain::traits::OutboxRepository;

const PROCESS_INTERVAL: Duration = Duration::from_secs(5);
const HOUSEKEEPING_INTERVAL: Duration = Duration::from_secs(3600);
/// How often the search index is checked, and filling it is tried again.
const SEARCH_INTERVAL: Duration = Duration::from_secs(60);
/// How long messages wait at most while the search index is being filled. A
/// batch of them can take longer, so this can't be a single step.
const SEARCH_TURN: Duration = Duration::from_secs(2);
const BATCH: i32 = 100;
/// Without a limit, a copy that is cut off could wait about 15 minutes for an
/// answer, and couldn't take the lock again meanwhile.
const QUERY_TIMEOUT: Duration = Duration::from_secs(10);

/// What is done with the messages.
#[async_trait]
pub(super) trait OutboxWork: Send + Sync {
    /// May run twice for a message, if it was interrupted.
    async fn handle(&self, message: &OutboxMessage) -> anyhow::Result<()>;

    /// Checks the search index, or fills a part of it. Returns whether there
    /// is more to do now.
    async fn fill_search_index(&self) -> bool;

    /// Runs every hour.
    async fn housekeeping(&self);
}

/// Processes messages while holding the outbox lock, until asked to stop.
pub(super) async fn run(
    work: &dyn OutboxWork,
    repo: &dyn OutboxRepository,
    database: &PgConnectOptions,
    stop: &CancellationToken,
) {
    info!("Waiting for the outbox lock");
    while let Some(mut lock) = OutboxLock::acquire(database, stop).await {
        info!("Got the outbox lock, processing messages");
        let result = process(work, repo, &mut lock, stop).await;
        // Also after an error: the next holder, which can be this copy,
        // takes up what was left unfinished.
        lock.release().await;
        if let Err(error) = result {
            error!("Interrupted processing the outbox: {error:#}");
            tokio::select! {
                _ = stop.cancelled() => {}
                _ = tokio::time::sleep(RETRY) => {}
            }
        }
    }
    info!("Stopped processing the outbox");
}

async fn process(
    work: &dyn OutboxWork,
    repo: &dyn OutboxRepository,
    lock: &mut OutboxLock,
    stop: &CancellationToken,
) -> anyhow::Result<()> {
    match within(repo.requeue_interrupted()).await? {
        0 => {}
        count => info!("Requeued {count} interrupted messages"),
    }

    let mut messages = interval(PROCESS_INTERVAL);
    let mut search = interval(SEARCH_INTERVAL);
    let mut housekeeping = interval(HOUSEKEEPING_INTERVAL);
    loop {
        tokio::select! {
            _ = stop.cancelled() => return Ok(()),
            _ = messages.tick() => {
                lock.check().await?;
                process_pending(work, repo, lock, stop).await?;
            }
            // Never at the same time as a message, which could be a newer
            // change of the same route.
            _ = search.tick() => {
                let turn = Instant::now();
                lock.check().await?;
                while work.fill_search_index().await {
                    if turn.elapsed() > SEARCH_TURN || stop.is_cancelled() {
                        search.reset_immediately();
                        break;
                    }
                    lock.check().await?;
                }
            }
            _ = housekeeping.tick() => {
                lock.check().await?;
                work.housekeeping().await;
            }
        }
    }
}

async fn process_pending(
    work: &dyn OutboxWork,
    repo: &dyn OutboxRepository,
    lock: &mut OutboxLock,
    stop: &CancellationToken,
) -> anyhow::Result<()> {
    let messages = within(repo.get_pending(BATCH)).await?;
    if !messages.is_empty() {
        info!("Processing {} outbox messages", messages.len());
    }
    for message in messages {
        if stop.is_cancelled() {
            return Ok(());
        }
        if !lock.start(message.id).await? {
            continue;
        }
        match work.handle(&message).await {
            Ok(()) => within(repo.mark_completed(message.id)).await?,
            Err(error) => {
                let error = format!("{error:#}");
                error!("Failed to process message {}: {error}", message.id);
                within(repo.mark_failed(message.id, &error)).await?;
            }
        }
    }
    Ok(())
}

async fn within<T>(query: impl Future<Output = Result<T>>) -> anyhow::Result<T> {
    Ok(timeout(QUERY_TIMEOUT, query).await.context("PostgreSQL did not answer")??)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use sqlx::{AssertSqlSafe, PgPool};
    use tokio::task::JoinHandle;
    use uuid::Uuid;

    use super::super::outbox_lock::APPLICATION_NAME;
    use super::*;
    use crate::domain::entities::OutboxMessageType;
    use crate::domain::traits::RouteRepository;
    use crate::infrastructure::repositories::{PgOutboxRepository, PgRouteRepository};
    use crate::infrastructure::search::elasticsearch_service::tests::{delete_index, refresh, service};
    use crate::infrastructure::search::{ElasticsearchService, IndexRefill, IndexState};

    /// Which worker handled which message, in the order they began.
    type Log = Arc<Mutex<Vec<(&'static str, Uuid)>>>;

    struct Recorder {
        name: &'static str,
        log: Log,
        delay: Duration,
    }

    #[async_trait]
    impl OutboxWork for Recorder {
        async fn handle(&self, message: &OutboxMessage) -> anyhow::Result<()> {
            self.log.lock().unwrap().push((self.name, message.id));
            tokio::time::sleep(self.delay).await;
            Ok(())
        }

        async fn fill_search_index(&self) -> bool {
            false
        }

        async fn housekeeping(&self) {}
    }

    /// A database of its own, because the lock and the queue cover all of it.
    /// Run with `TEST_DATABASE_URL=postgres://... cargo test -- --ignored`.
    struct Database {
        admin: PgPool,
        name: String,
        pool: PgPool,
        log: Log,
    }

    impl Database {
        async fn new() -> Self {
            let admin = PgPool::connect(&std::env::var("TEST_DATABASE_URL").unwrap()).await.unwrap();
            let name = format!("outbox_{}", Uuid::new_v4().simple());
            sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}"))).execute(&admin).await.unwrap();
            let pool = PgPool::connect_with(admin.connect_options().as_ref().clone().database(&name)).await.unwrap();
            sqlx::migrate!("./migrations").run(&pool).await.unwrap();
            sqlx::query("DELETE FROM outbox_messages").execute(&pool).await.unwrap();
            Self { admin, name, pool, log: Log::default() }
        }

        async fn drop(self) {
            self.pool.close().await;
            let drop = format!("DROP DATABASE {} WITH (FORCE)", self.name);
            sqlx::query(AssertSqlSafe(drop)).execute(&self.admin).await.unwrap();
        }

        /// Queues messages, one millisecond apart, and returns their ids.
        async fn queue(&self, count: i32) -> Vec<Uuid> {
            sqlx::query_scalar(
                "WITH added AS (INSERT INTO outbox_messages (id, message_type, payload, status, max_retries, created_at) \
                 SELECT gen_random_uuid(), 'SyncRoute', '{}', 'Pending', 3, NOW() - INTERVAL '1 hour' + n * INTERVAL '1 ms' \
                 FROM generate_series(1, $1) n RETURNING id, created_at) SELECT id FROM added ORDER BY created_at",
            )
            .bind(count)
            .fetch_all(&self.pool)
            .await
            .unwrap()
        }

        fn worker(&self, name: &'static str, delay: Duration) -> (CancellationToken, JoinHandle<()>) {
            let (stop, pool) = (CancellationToken::new(), self.pool.clone());
            let work = Recorder { name, log: self.log.clone(), delay };
            let stopped = stop.clone();
            let task = tokio::spawn(async move {
                let repo = PgOutboxRepository::new(pool.clone());
                run(&work, &repo, &pool.connect_options(), &stopped).await;
            });
            (stop, task)
        }

        fn log(&self) -> Vec<(&'static str, Uuid)> {
            self.log.lock().unwrap().clone()
        }

        async fn completed(&self) -> i64 {
            sqlx::query_scalar("SELECT COUNT(*) FROM outbox_messages WHERE status = 'Completed'")
                .fetch_one(&self.pool)
                .await
                .unwrap()
        }

        async fn wait_for_completed(&self, count: i64) {
            let started = Instant::now();
            while self.completed().await < count {
                assert!(started.elapsed() < Duration::from_secs(30), "still {}", self.completed().await);
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }

        /// Ends the connection that holds the lock.
        async fn cut_holder(&self) {
            let ended: Vec<bool> = sqlx::query_scalar(
                "SELECT pg_terminate_backend(a.pid) FROM pg_locks l JOIN pg_stat_activity a USING (pid) \
                 WHERE l.locktype = 'advisory' AND l.granted AND a.application_name = $1 AND a.datname = $2",
            )
            .bind(APPLICATION_NAME)
            .bind(&self.name)
            .fetch_all(&self.pool)
            .await
            .unwrap();
            assert_eq!(ended, [true]);
        }
    }

    /// Keeps a search index, as the API does.
    struct Indexer {
        name: &'static str,
        search: Arc<ElasticsearchService>,
        routes: Arc<PgRouteRepository>,
        refill: IndexRefill,
        /// Who filled a part of the index.
        steps: Arc<Mutex<Vec<&'static str>>>,
    }

    #[async_trait]
    impl OutboxWork for Indexer {
        async fn handle(&self, message: &OutboxMessage) -> anyhow::Result<()> {
            let id = Uuid::parse_str(message.payload["route_id"].as_str().unwrap())?;
            if message.message_type == OutboxMessageType::DeleteRouteIndex {
                return self.search.delete_route(id).await;
            }
            match self.routes.get_by_id(id).await? {
                Some(route) => self.search.index_route(&route).await,
                None => Ok(()),
            }
        }

        async fn fill_search_index(&self) -> bool {
            let more = self.refill.step().await.unwrap();
            if more {
                self.steps.lock().unwrap().push(self.name);
            }
            more
        }

        async fn housekeeping(&self) {}
    }

    /// Also needs `TEST_SEARCH_URL`.
    #[tokio::test]
    #[ignore = "needs PostgreSQL and Elasticsearch or OpenSearch"]
    async fn a_lost_index_is_filled_by_one_copy_while_routes_change() {
        let database = Database::new().await;
        let (pool, workspace) = (&database.pool, Uuid::new_v4());
        sqlx::query("INSERT INTO workspaces (id, name) VALUES ($1, 'w')").bind(workspace).execute(pool).await.unwrap();
        sqlx::query("INSERT INTO routes (id, switch, link, dest) SELECT gen_random_uuid(), 'main', 'spring' || n, 'https://example.com/' || n FROM generate_series(1, 100000) n")
            .execute(pool).await.unwrap();
        sqlx::query("INSERT INTO route_properties (id, route_id, workspace_id) SELECT gen_random_uuid(), id, $1 FROM routes")
            .bind(workspace).execute(pool).await.unwrap();

        let (search, steps) = (Arc::new(service()), Arc::new(Mutex::new(Vec::new())));
        let copies = ["a", "b"].map(|name| {
            let routes = Arc::new(PgRouteRepository::new(pool.clone()));
            let refill = IndexRefill::new(search.clone(), routes.clone());
            let work = Indexer { name, search: search.clone(), routes, refill, steps: steps.clone() };
            let (stop, pool) = (CancellationToken::new(), pool.clone());
            let stopped = stop.clone();
            let task = tokio::spawn(async move {
                run(&work, &PgOutboxRepository::new(pool.clone()), &pool.connect_options(), &stopped).await;
            });
            (stop, task)
        });

        // Changes all over the table, as long as the index is being filled.
        let started = Instant::now();
        let queue = PgOutboxRepository::new(pool.clone());
        let mut changed = 0;
        while search.index_state().await.unwrap() != IndexState::Complete {
            assert!(started.elapsed() < Duration::from_secs(600));
            let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM routes WHERE link LIKE 'spring%' ORDER BY random() LIMIT 2")
                .fetch_all(pool).await.unwrap();
            sqlx::query("UPDATE routes SET link = 'renamed' WHERE id = $1").bind(ids[0]).execute(pool).await.unwrap();
            queue.create(&OutboxMessage::index_route(ids[0])).await.unwrap();
            sqlx::query("DELETE FROM routes WHERE id = $1").bind(ids[1]).execute(pool).await.unwrap();
            queue.create(&OutboxMessage::delete_route_index(ids[1])).await.unwrap();
            changed += 1;
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        println!("filled in {:?} during {changed} renames and deletions", started.elapsed());
        database.wait_for_completed(2 * changed).await;
        refresh(&search).await;

        let indexed = async |id: Uuid| search.indexed_link(id).await;
        let links: Vec<(Uuid, String)> = sqlx::query_as("SELECT id, link FROM routes").fetch_all(pool).await.unwrap();
        assert_eq!(search.count().await, links.len() as i64, "no deleted route is left");
        assert_eq!(links.len() as i64, 100_000 - changed);
        for (id, _) in links.iter().filter(|(_, link)| link == "renamed") {
            assert_eq!(indexed(*id).await.as_deref(), Some("renamed"));
        }
        assert_eq!(search.search("renamed", workspace, 1, 1).await.unwrap().total_count, changed);
        let steps = steps.lock().unwrap().clone();
        assert!(changed > 5 && steps.len() > 100 && steps.iter().all(|name| *name == steps[0]), "{changed} {steps:?}");

        for (stop, task) in copies {
            stop.cancel();
            task.await.unwrap();
        }
        delete_index(&search).await;
        database.drop().await;
    }

    fn ids(log: &[(&'static str, Uuid)]) -> Vec<Uuid> {
        log.iter().map(|(_, id)| *id).collect()
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn one_of_two_workers_handles_each_message_once_and_in_order() {
        let database = Database::new().await;
        let queued = database.queue(100).await;
        let workers = [database.worker("a", Duration::ZERO), database.worker("b", Duration::ZERO)];

        database.wait_for_completed(100).await;
        // Long enough for the other one to look at the queue too.
        tokio::time::sleep(PROCESS_INTERVAL + RETRY).await;

        let log = database.log();
        assert_eq!(ids(&log), queued);
        assert!(log.iter().all(|(name, _)| *name == log[0].0));
        for (stop, task) in workers {
            stop.cancel();
            task.await.unwrap();
        }
        database.drop().await;
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_stopped_worker_finishes_its_message_and_hands_over() {
        let database = Database::new().await;
        let queued = database.queue(20).await;
        let (stop_a, a) = database.worker("a", Duration::from_millis(100));
        database.wait_for_completed(3).await;
        let (stop_b, b) = database.worker("b", Duration::ZERO);

        stop_a.cancel();
        a.await.unwrap();
        let by_a = database.log().len();
        assert_eq!(database.completed().await, by_a as i64);
        let stopped = Instant::now();
        database.wait_for_completed(20).await;
        assert!(stopped.elapsed() < RETRY * 2, "took {:?}", stopped.elapsed());

        let log = database.log();
        assert_eq!(ids(&log), queued);
        assert!(log[..by_a].iter().all(|(name, _)| *name == "a"));
        assert!(log[by_a..].iter().all(|(name, _)| *name == "b"));
        stop_b.cancel();
        b.await.unwrap();
        database.drop().await;
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_worker_that_lost_the_lock_starts_no_other_message() {
        let database = Database::new().await;
        let queued = database.queue(10).await;
        // Holds each message longer than the other needs to take over.
        let (stop_a, a) = database.worker("a", RETRY * 3);
        while database.log().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let (stop_b, b) = database.worker("b", Duration::ZERO);
        tokio::time::sleep(Duration::from_millis(500)).await; // b is waiting

        database.cut_holder().await;
        database.wait_for_completed(10).await;
        tokio::time::sleep(RETRY * 3).await; // a is done with its message

        let log = database.log();
        assert_eq!(log[0], ("a", queued[0]));
        assert_eq!(ids(&log[1..]), queued, "b repeats the interrupted one and does the rest");
        assert!(log[1..].iter().all(|(name, _)| *name == "b"));
        for (stop, task) in [(stop_a, a), (stop_b, b)] {
            stop.cancel();
            task.await.unwrap();
        }
        database.drop().await;
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn a_lost_lock_marks_no_message() {
        let database = Database::new().await;
        let queued = database.queue(1).await;
        let stop = CancellationToken::new();
        let mut lock = OutboxLock::acquire(&database.pool.connect_options(), &stop).await.unwrap();

        database.cut_holder().await;

        assert!(lock.start(queued[0]).await.is_err());
        let status: String =
            sqlx::query_scalar("SELECT status FROM outbox_messages").fetch_one(&database.pool).await.unwrap();
        assert_eq!(status, "Pending");
        database.drop().await;
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn interrupted_messages_of_every_type_are_repeated() {
        let database = Database::new().await;
        let types = [
            "IndexRoute", "DeleteRouteIndex", "VerifyDomain", "CheckRouteSafety", "DeleteRouteSafetyCheck",
            "PublishNotificationEvent", "PropagateConversion", "RemoveDomainVerification", "ReconcileEntitlements",
            "SyncDomainRoutes", "SyncRoute", "ReconcileOwnerBlock",
        ];
        for message_type in types {
            sqlx::query(
                "INSERT INTO outbox_messages (id, message_type, payload, status, max_retries) \
                 VALUES (gen_random_uuid(), $1, '{}', 'Processing', 3)",
            )
            .bind(message_type)
            .execute(&database.pool)
            .await
            .unwrap();
        }
        let (stop, task) = database.worker("a", Duration::ZERO);
        database.wait_for_completed(types.len() as i64).await;
        stop.cancel();
        task.await.unwrap();
        database.drop().await;
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn old_completed_messages_are_deleted() {
        let database = Database::new().await;
        database.queue(2).await;
        sqlx::query("UPDATE outbox_messages SET status = 'Completed', processed_at = NOW() - INTERVAL '8 days'")
            .execute(&database.pool)
            .await
            .unwrap();
        database.queue(1).await;
        let repo = PgOutboxRepository::new(database.pool.clone());
        assert_eq!(repo.cleanup_completed(7).await.unwrap(), 2);
        database.drop().await;
    }
}
