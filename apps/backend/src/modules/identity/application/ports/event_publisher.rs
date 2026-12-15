use crate::modules::identity::domain::DomainEvent;
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum EventPublishError {
    #[error("failed to publish event: {0}")]
    Publish(String),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("database error: {0}")]
    Database(String),
}

#[async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError>;
}

/// Transactional event publisher for writing events to outbox within a database transaction
/// Also implements EventPublisher for non-transactional use
#[async_trait]
pub trait TransactionalEventPublisher: EventPublisher {
    /// Publish events to outbox table within an existing transaction
    async fn publish_to_outbox(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        events: Vec<DomainEvent>,
    ) -> Result<(), EventPublishError>;
}

#[async_trait]
impl<T: EventPublisher + ?Sized> EventPublisher for Arc<T> {
    async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError> {
        (**self).publish(events).await
    }
}

#[async_trait]
impl<T: TransactionalEventPublisher + ?Sized> TransactionalEventPublisher for Arc<T> {
    async fn publish_to_outbox(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        events: Vec<DomainEvent>,
    ) -> Result<(), EventPublishError> {
        (**self).publish_to_outbox(tx, events).await
    }
}
