use redis::aio::ConnectionManager;
use sqlx::{PgPool, Row};
use std::collections::HashMap;
use std::sync::Arc;
use time::OffsetDateTime;
use tokio::sync::Mutex;
use tokio::time::{Duration, interval};
use tracing::{debug, error, info, warn};

/// Configuration for the outbox publisher
#[derive(Clone, Debug)]
pub struct OutboxPublisherConfig {
    pub poll_interval: Duration,
    pub batch_size: i64,
    pub max_attempts: i32,
    /// How often published rows are pruned, if pruning is enabled.
    pub prune_interval: Duration,
    /// Retention window for published rows before they are deleted.
    pub prune_retention: Duration,
    /// Maximum number of rows removed per prune pass.
    pub prune_batch_size: i64,
}

impl Default for OutboxPublisherConfig {
    fn default() -> Self {
        Self {
            poll_interval: Duration::from_secs(1),
            batch_size: 100,
            max_attempts: 10,
            prune_interval: Duration::from_secs(300),
            prune_retention: Duration::from_secs(3600),
            prune_batch_size: 10_000,
        }
    }
}

/// Module stream configuration
#[derive(Clone, Debug)]
pub struct ModuleStreamConfig {
    pub module: String,
    pub stream_name: String,
}

/// Multi-module outbox publisher that reads from PostgreSQL outbox table
/// and publishes to different Valkey streams based on the module column
pub struct MultiModuleOutboxPublisher {
    pool: PgPool,
    valkey_manager: Arc<Mutex<ConnectionManager>>,
    config: OutboxPublisherConfig,
    module_streams: HashMap<String, String>, // module -> stream_name
}

impl MultiModuleOutboxPublisher {
    pub fn new(
        pool: PgPool,
        valkey_manager: ConnectionManager,
        module_streams: Vec<ModuleStreamConfig>,
    ) -> Self {
        let mut streams = HashMap::new();
        for msc in module_streams {
            streams.insert(msc.module, msc.stream_name);
        }
        Self {
            pool,
            valkey_manager: Arc::new(Mutex::new(valkey_manager)),
            config: OutboxPublisherConfig::default(),
            module_streams: streams,
        }
    }

    pub fn with_config(mut self, config: OutboxPublisherConfig) -> Self {
        self.config = config;
        self
    }

    /// Start the outbox publisher as a background task
    pub fn start(self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            self.run().await;
        })
    }

    async fn run(mut self) {
        info!(
            "Starting multi-module outbox publisher for modules: {:?}",
            self.module_streams.keys().collect::<Vec<_>>()
        );
        let mut publish_interval = interval(self.config.poll_interval);
        let mut prune_interval = interval(self.config.prune_interval);
        // The first tick completes immediately; skip it so pruning does not run
        // before the publisher has had a chance to publish anything.
        prune_interval.tick().await;

        loop {
            tokio::select! {
                _ = publish_interval.tick() => {
                    if let Err(e) = self.process_batch().await {
                        error!("Multi-module outbox publisher error: {}", e);
                    }
                }
                _ = prune_interval.tick() => {
                    if let Err(e) = self.prune_published().await {
                        error!("Multi-module outbox prune error: {}", e);
                    }
                }
            }
        }
    }

    /// Process a batch of unpublished events from the outbox table
    async fn process_batch(&mut self) -> Result<(), anyhow::Error> {
        let mut conn = self.valkey_manager.lock().await;

        // Fetch unpublished events grouped by module
        for (module, stream_name) in &self.module_streams {
            let rows = sqlx::query(
                r#"
                SELECT id, aggregate_type, aggregate_id, event_type, payload, attempts, last_error
                FROM outbox
                WHERE module = $1
                  AND published_at IS NULL
                  AND attempts < $2
                ORDER BY created_at
                LIMIT $3
                "#,
            )
            .bind(module)
            .bind(self.config.max_attempts)
            .bind(self.config.batch_size)
            .fetch_all(&self.pool)
            .await?;

            for row in rows {
                let id: uuid::Uuid = row.try_get("id")?;
                let aggregate_type: String = row.try_get("aggregate_type")?;
                let aggregate_id: String = row.try_get("aggregate_id")?;
                let event_type: String = row.try_get("event_type")?;
                let payload: serde_json::Value = row.try_get("payload")?;
                let attempts: i32 = row.try_get("attempts")?;

                let _event_data = serde_json::json!({
                    "event_type": event_type,
                    "aggregate_type": aggregate_type,
                    "aggregate_id": aggregate_id,
                    "payload": payload,
                    "module": module,
                });

                // Try to publish to Valkey stream
                let publish_result: Result<(), redis::RedisError> = redis::cmd("XADD")
                    .arg(stream_name)
                    .arg("*")
                    .arg("event_type")
                    .arg(&event_type)
                    .arg("aggregate_type")
                    .arg(&aggregate_type)
                    .arg("aggregate_id")
                    .arg(&aggregate_id)
                    .arg("payload")
                    .arg(payload.to_string())
                    .arg("module")
                    .arg(module)
                    .query_async(&mut *conn)
                    .await;

                match publish_result {
                    Ok(_) => {
                        // Mark as published
                        sqlx::query(
                            r#"
                            UPDATE outbox
                            SET published_at = NOW()
                            WHERE id = $1
                            "#,
                        )
                        .bind(id)
                        .execute(&self.pool)
                        .await?;
                        debug!(
                            "Published event {} from module {} to stream {}",
                            id, module, stream_name
                        );
                    }
                    Err(e) => {
                        // Increment attempts and store error
                        let new_attempts = attempts + 1;
                        let error_msg = e.to_string();

                        sqlx::query(
                            r#"
                            UPDATE outbox
                            SET attempts = $1, last_error = $2
                            WHERE id = $3
                            "#,
                        )
                        .bind(new_attempts)
                        .bind(&error_msg)
                        .bind(id)
                        .execute(&self.pool)
                        .await?;

                        warn!(
                            "Failed to publish event {} from module {} (attempt {}/{}): {}",
                            id, module, new_attempts, self.config.max_attempts, error_msg
                        );

                        if new_attempts >= self.config.max_attempts {
                            error!(
                                "Event {} from module {} failed after {} attempts, moving to dead letter",
                                id, module, self.config.max_attempts
                            );
                            // Could add dead letter queue logic here
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Deletes published outbox rows older than the retention window.
    ///
    /// Without this the `outbox` table grows without bound: every domain event
    /// inserts a row and the publisher only stamps `published_at`, never
    /// removes it. Under sustained load this bloats the database (and its
    /// shared buffers) indefinitely.
    async fn prune_published(&self) -> Result<u64, anyhow::Error> {
        let cutoff = OffsetDateTime::now_utc() - self.config.prune_retention;

        let deleted = sqlx::query(
            r#"
            DELETE FROM outbox
            WHERE id IN (
                SELECT id FROM outbox
                WHERE published_at IS NOT NULL
                  AND published_at < $1
                LIMIT $2
            )
            "#,
        )
        .bind(cutoff)
        .bind(self.config.prune_batch_size)
        .execute(&self.pool)
        .await?
        .rows_affected();

        if deleted > 0 {
            info!(
                "Pruned {} published outbox rows older than {:?}",
                deleted, self.config.prune_retention
            );
        }

        Ok(deleted)
    }
}
