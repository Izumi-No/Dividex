use crate::modules::identity::application::ports::event_publisher::{
    EventPublisher, TransactionalEventPublisher as TxEventPublisher,
};
use crate::modules::identity::domain::DomainEvent;
use redis::aio::ConnectionManager;
use sqlx::{PgPool, Row};
use time::OffsetDateTime;
use tokio::time::{Duration, interval};
use tracing::{debug, error, info};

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

/// Outbox publisher that reads from PostgreSQL outbox table and publishes to Valkey stream
pub struct OutboxPublisher {
    pool: PgPool,
    valkey_manager: ConnectionManager,
    config: OutboxPublisherConfig,
    stream_name: String,
}

impl OutboxPublisher {
    pub fn new(pool: PgPool, valkey_manager: ConnectionManager, stream_name: String) -> Self {
        Self {
            pool,
            valkey_manager,
            config: OutboxPublisherConfig::default(),
            stream_name,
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
        info!("Starting outbox publisher for stream: {}", self.stream_name);
        let mut publish_interval = interval(self.config.poll_interval);
        let mut prune_interval = interval(self.config.prune_interval);
        // The first tick completes immediately; skip it so pruning does not run
        // before the publisher has had a chance to publish anything.
        prune_interval.tick().await;

        loop {
            tokio::select! {
                _ = publish_interval.tick() => {
                    if let Err(e) = self.process_batch().await {
                        error!("Outbox publisher error: {}", e);
                    }
                }
                _ = prune_interval.tick() => {
                    if let Err(e) = self.prune_published().await {
                        error!("Outbox prune error: {}", e);
                    }
                }
            }
        }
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
            debug!("Pruned {} published outbox rows", deleted);
        }

        Ok(deleted)
    }

    async fn process_batch(&mut self) -> Result<(), anyhow::Error> {
        let events = self.fetch_unpublished_events().await?;

        if events.is_empty() {
            return Ok(());
        }

        debug!("Processing {} outbox events", events.len());

        for event in events {
            if let Err(e) = self.publish_event(&event).await {
                error!("Failed to publish event {}: {}", event.id, e);
                self.record_failure(&event, &e.to_string()).await?;
            } else {
                self.mark_published(&event).await?;
            }
        }

        Ok(())
    }

    async fn fetch_unpublished_events(&self) -> Result<Vec<OutboxEvent>, anyhow::Error> {
        let rows = sqlx::query(
            r#"
            SELECT id, aggregate_type, aggregate_id, event_type, payload, attempts
            FROM outbox
            WHERE published_at IS NULL AND attempts < $1
            ORDER BY created_at ASC
            LIMIT $2
            FOR UPDATE SKIP LOCKED
            "#,
        )
        .bind(self.config.max_attempts)
        .bind(self.config.batch_size)
        .fetch_all(&self.pool)
        .await?;

        let mut events = Vec::new();
        for row in rows {
            events.push(OutboxEvent {
                id: row.try_get("id")?,
                aggregate_type: row.try_get("aggregate_type")?,
                aggregate_id: row.try_get("aggregate_id")?,
                event_type: row.try_get("event_type")?,
                payload: row.try_get("payload")?,
            });
        }

        Ok(events)
    }

    async fn publish_event(&mut self, event: &OutboxEvent) -> Result<(), anyhow::Error> {
        // Publish to Valkey stream
        let payload = serde_json::to_string(&event.payload)?;

        let _: String = redis::cmd("XADD")
            .arg(&self.stream_name)
            .arg("*")
            .arg("aggregate_type")
            .arg(&event.aggregate_type)
            .arg("aggregate_id")
            .arg(&event.aggregate_id)
            .arg("event_type")
            .arg(&event.event_type)
            .arg("payload")
            .arg(&payload)
            .query_async(&mut self.valkey_manager)
            .await?;

        debug!(
            "Published event {} to stream {}",
            event.id, self.stream_name
        );
        Ok(())
    }

    async fn mark_published(&self, event: &OutboxEvent) -> Result<(), anyhow::Error> {
        sqlx::query(
            r#"
            UPDATE outbox
            SET published_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(event.id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn record_failure(&self, event: &OutboxEvent, error: &str) -> Result<(), anyhow::Error> {
        sqlx::query(
            r#"
            UPDATE outbox
            SET attempts = attempts + 1, last_error = $1
            WHERE id = $2
            "#,
        )
        .bind(error)
        .bind(event.id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

#[derive(Debug)]
struct OutboxEvent {
    id: uuid::Uuid,
    aggregate_type: String,
    aggregate_id: String,
    event_type: String,
    payload: serde_json::Value,
}

/// Event publisher that writes to the PostgreSQL outbox table (for use within transactions)
pub struct TransactionalEventPublisher {
    pool: PgPool,
}

impl TransactionalEventPublisher {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Write events to outbox table within the current transaction
    pub async fn publish_to_outbox(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        events: Vec<DomainEvent>,
    ) -> Result<(), crate::modules::identity::application::ports::event_publisher::EventPublishError>
    {
        for event in events {
            let (aggregate_type, aggregate_id, event_type, payload) =
                self.event_to_outbox(&event)?;

            sqlx::query(
                r#"
                INSERT INTO outbox (aggregate_type, aggregate_id, event_type, payload)
                VALUES ($1, $2, $3, $4)
                "#,
            )
            .bind(aggregate_type)
            .bind(aggregate_id)
            .bind(event_type)
            .bind(payload)
            .execute(tx.as_mut())
            .await
            .map_err(|e| crate::modules::identity::application::ports::event_publisher::EventPublishError::Database(e.to_string()))?;
        }
        Ok(())
    }

    fn event_to_outbox(
        &self,
        event: &DomainEvent,
    ) -> Result<
        (String, String, String, serde_json::Value),
        crate::modules::identity::application::ports::event_publisher::EventPublishError,
    > {
        use crate::modules::identity::domain::DomainEvent;
        match event {
            DomainEvent::UserRegistered {
                user_id,
                email,
                role,
            } => Ok((
                "User".to_string(),
                user_id.to_string(),
                "UserRegistered".to_string(),
                serde_json::json!({
                    "user_id": user_id.to_string(),
                    "email": email.to_string(),
                    "role": Into::<&str>::into(*role),
                }),
            )),
            DomainEvent::UserPasswordChanged { user_id } => Ok((
                "User".to_string(),
                user_id.to_string(),
                "UserPasswordChanged".to_string(),
                serde_json::json!({
                    "user_id": user_id.to_string(),
                }),
            )),
            DomainEvent::UserDemoted { user_id, old_role } => Ok((
                "User".to_string(),
                user_id.to_string(),
                "UserDemoted".to_string(),
                serde_json::json!({
                    "user_id": user_id.to_string(),
                    "old_role": Into::<&str>::into(*old_role),
                    "new_role": "member",
                }),
            )),
            DomainEvent::UserRemoved { user_id } => Ok((
                "User".to_string(),
                user_id.to_string(),
                "UserRemoved".to_string(),
                serde_json::json!({
                    "user_id": user_id.to_string(),
                }),
            )),
            DomainEvent::RefreshSessionIssued {
                session_id,
                user_id,
                expires_at,
            } => Ok((
                "RefreshSession".to_string(),
                session_id.to_string(),
                "RefreshSessionIssued".to_string(),
                serde_json::json!({
                    "session_id": session_id.to_string(),
                    "user_id": user_id.to_string(),
                    "expires_at": expires_at.to_string(),
                }),
            )),
            DomainEvent::RefreshSessionRevoked {
                session_id,
                user_id,
            } => Ok((
                "RefreshSession".to_string(),
                session_id.to_string(),
                "RefreshSessionRevoked".to_string(),
                serde_json::json!({
                    "session_id": session_id.to_string(),
                    "user_id": user_id.to_string(),
                }),
            )),
        }
    }
}

/// EventPublisher implementation for TransactionalEventPublisher
/// Uses a new transaction for each publish call (for non-transactional use cases)
#[async_trait::async_trait]
impl EventPublisher for TransactionalEventPublisher {
    async fn publish(
        &self,
        events: Vec<DomainEvent>,
    ) -> Result<(), crate::modules::identity::application::ports::event_publisher::EventPublishError>
    {
        // For non-transactional use, start a new transaction
        let mut tx = self.pool.begin().await
            .map_err(|e| crate::modules::identity::application::ports::event_publisher::EventPublishError::Database(e.to_string()))?;

        self.publish_to_outbox(&mut tx, events).await
            .map_err(|e| crate::modules::identity::application::ports::event_publisher::EventPublishError::Database(e.to_string()))?;

        tx.commit().await
            .map_err(|e| crate::modules::identity::application::ports::event_publisher::EventPublishError::Database(e.to_string()))?;

        Ok(())
    }
}

#[async_trait::async_trait]
impl TxEventPublisher for TransactionalEventPublisher {
    async fn publish_to_outbox(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        events: Vec<DomainEvent>,
    ) -> Result<(), crate::modules::identity::application::ports::event_publisher::EventPublishError>
    {
        self.publish_to_outbox(tx, events).await
    }
}

/// Wrapper that implements EventPublisher using TransactionalEventPublisher
/// This is for use outside transactions (e.g., in tests or simple cases)
pub struct OutboxEventPublisher {
    inner: TransactionalEventPublisher,
}

impl OutboxEventPublisher {
    pub fn new(pool: PgPool) -> Self {
        Self {
            inner: TransactionalEventPublisher::new(pool),
        }
    }
}

#[async_trait::async_trait]
impl EventPublisher for OutboxEventPublisher {
    async fn publish(
        &self,
        events: Vec<DomainEvent>,
    ) -> Result<(), crate::modules::identity::application::ports::event_publisher::EventPublishError>
    {
        // For non-transactional use, start a new transaction
        let mut tx = self.inner.pool.begin().await
            .map_err(|e| crate::modules::identity::application::ports::event_publisher::EventPublishError::Database(e.to_string()))?;

        self.inner.publish_to_outbox(&mut tx, events).await
            .map_err(|e| crate::modules::identity::application::ports::event_publisher::EventPublishError::Database(e.to_string()))?;

        tx.commit().await
            .map_err(|e| crate::modules::identity::application::ports::event_publisher::EventPublishError::Database(e.to_string()))?;

        Ok(())
    }
}
