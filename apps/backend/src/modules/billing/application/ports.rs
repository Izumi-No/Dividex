use crate::modules::billing::domain::events::DomainEvent;
use async_trait::async_trait;
use sqlx::Transaction;
use std::sync::Arc;

/// Re-export domain repository traits as application ports
pub use crate::modules::billing::domain::repositories::{BillRepository, BillTypeRepository};
pub use crate::modules::household::domain::repositories::{HouseholdRepository, MemberRepository};
pub use crate::modules::billing::domain::services::OcrService;

pub type BillRepositoryPort = dyn BillRepository;
pub type BillTypeRepositoryPort = dyn BillTypeRepository;
pub type HouseholdRepositoryPort = dyn HouseholdRepository;
pub type MemberRepositoryPort = dyn MemberRepository;
pub type OcrServicePort = dyn OcrService;

/// Event publisher port
#[async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError>;
}

#[derive(Debug, thiserror::Error)]
pub enum EventPublishError {
    #[error("failed to publish event: {0}")]
    Publish(String),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("database error: {0}")]
    Database(String),
}

// Blanket impl for Arc<T>
#[async_trait]
impl<T: EventPublisher + ?Sized> EventPublisher for Arc<T> {
    async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError> {
        (**self).publish(events).await
    }
}

/// Transactional event publisher for writing events to outbox within a database transaction
/// Also implements EventPublisher for non-transactional use
#[async_trait]
pub trait TransactionalEventPublisher: EventPublisher {
    /// Publish events to outbox table within an existing transaction
    async fn publish_to_outbox(
        &self,
        tx: &mut Transaction<'static, sqlx::Postgres>,
        events: Vec<DomainEvent>,
    ) -> Result<(), EventPublishError>;
}

#[async_trait]
impl<T: TransactionalEventPublisher + ?Sized> TransactionalEventPublisher for Arc<T> {
    async fn publish_to_outbox(
        &self,
        tx: &mut Transaction<'static, sqlx::Postgres>,
        events: Vec<DomainEvent>,
    ) -> Result<(), EventPublishError> {
        (**self).publish_to_outbox(tx, events).await
    }
}

/// Unit of Work trait for transactional operations
/// Uses associated types for repository implementations
#[async_trait]
pub trait UnitOfWork: Send + Sync {
    type BillRepo: BillRepository;
    type BillTypeRepo: BillTypeRepository;
    type HouseholdRepo: HouseholdRepository;
    type MemberRepo: MemberRepository;

    async fn bill_repo(&mut self) -> &mut Self::BillRepo;
    async fn bill_type_repo(&mut self) -> &mut Self::BillTypeRepo;
    async fn household_repo(&mut self) -> &mut Self::HouseholdRepo;
    async fn member_repo(&mut self) -> &mut Self::MemberRepo;
    async fn commit(self) -> Result<(), sqlx::Error>;
    async fn rollback(self) -> Result<(), sqlx::Error>;
    
    /// Get mutable access to the underlying transaction for event publishing
    fn transaction(&mut self) -> Option<&mut Transaction<'static, sqlx::Postgres>>;
}