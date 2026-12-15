use crate::modules::household::application::ports::{
    EventPublishError, EventPublisher,
    TransactionalEventPublisher as TransactionalEventPublisherPort,
};
use crate::modules::household::domain::events::DomainEvent;
use async_trait::async_trait;
use sqlx::{PgPool, Transaction};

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
        tx: &mut Transaction<'_, sqlx::Postgres>,
        events: Vec<DomainEvent>,
    ) -> Result<(), EventPublishError> {
        for event in events {
            let (aggregate_type, aggregate_id, event_type, payload) =
                self.event_to_outbox(&event)?;

            sqlx::query(
                r#"
                INSERT INTO outbox (aggregate_type, aggregate_id, event_type, payload, module)
                VALUES ($1, $2, $3, $4, $5)
                "#,
            )
            .bind(aggregate_type)
            .bind(aggregate_id)
            .bind(event_type)
            .bind(payload)
            .bind("household")
            .execute(tx.as_mut())
            .await
            .map_err(|e| EventPublishError::Publish(e.to_string()))?;
        }
        Ok(())
    }

    fn event_to_outbox(
        &self,
        event: &DomainEvent,
    ) -> Result<(String, String, String, serde_json::Value), EventPublishError> {
        use crate::modules::household::domain::events::DomainEvent;
        match event {
            DomainEvent::HouseholdCreated {
                household_id,
                name,
                created_by,
                occurred_at,
            } => Ok((
                "household".to_string(),
                household_id.to_string(),
                "household.created".to_string(),
                serde_json::json!({
                    "household_id": household_id.to_string(),
                    "name": name,
                    "created_by": created_by.to_string(),
                    "occurred_at": occurred_at.to_string(),
                }),
            )),
            DomainEvent::MemberAdded {
                household_id,
                member_id,
                user_id,
                added_by,
                occurred_at,
            } => Ok((
                "member".to_string(),
                member_id.to_string(),
                "member.added".to_string(),
                serde_json::json!({
                    "member_id": member_id.to_string(),
                    "household_id": household_id.to_string(),
                    "user_id": user_id.to_string(),
                    "added_by": added_by.to_string(),
                    "occurred_at": occurred_at.to_string(),
                }),
            )),
            DomainEvent::MemberRemoved {
                household_id,
                member_id,
                user_id,
                removed_by,
                occurred_at,
            } => Ok((
                "member".to_string(),
                member_id.to_string(),
                "member.removed".to_string(),
                serde_json::json!({
                    "member_id": member_id.to_string(),
                    "household_id": household_id.to_string(),
                    "user_id": user_id.to_string(),
                    "removed_by": removed_by.to_string(),
                    "occurred_at": occurred_at.to_string(),
                }),
            )),
            DomainEvent::MemberWeightUpdated {
                household_id,
                member_id,
                user_id,
                old_weight,
                new_weight,
                updated_by,
                occurred_at,
            } => Ok((
                "member".to_string(),
                member_id.to_string(),
                "member.weight_updated".to_string(),
                serde_json::json!({
                    "member_id": member_id.to_string(),
                    "household_id": household_id.to_string(),
                    "user_id": user_id.to_string(),
                    "old_weight_bps": old_weight.basis_points(),
                    "new_weight_bps": new_weight.basis_points(),
                    "updated_by": updated_by.to_string(),
                    "occurred_at": occurred_at.to_string(),
                }),
            )),
        }
    }
}

/// Non-transactional publishing: writes events to the outbox in their own transaction.
#[async_trait]
impl EventPublisher for TransactionalEventPublisher {
    async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| EventPublishError::Publish(e.to_string()))?;
        self.publish_to_outbox(&mut tx, events).await?;
        tx.commit()
            .await
            .map_err(|e| EventPublishError::Publish(e.to_string()))?;
        Ok(())
    }
}

/// Transactional publishing: writes events to the outbox using the caller's transaction.
#[async_trait]
impl TransactionalEventPublisherPort for TransactionalEventPublisher {
    async fn publish_to_outbox(
        &self,
        tx: &mut Transaction<'static, sqlx::Postgres>,
        events: Vec<DomainEvent>,
    ) -> Result<(), EventPublishError> {
        TransactionalEventPublisher::publish_to_outbox(self, tx, events).await
    }
}

/// Wrapper that implements EventPublisher using TransactionalEventPublisher (for non-transactional use)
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

#[async_trait]
impl EventPublisher for OutboxEventPublisher {
    async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError> {
        // For non-transactional use, we create a new transaction
        let mut tx = self
            .inner
            .pool
            .begin()
            .await
            .map_err(|e| EventPublishError::Publish(e.to_string()))?;
        self.inner.publish_to_outbox(&mut tx, events).await?;
        tx.commit()
            .await
            .map_err(|e| EventPublishError::Publish(e.to_string()))?;
        Ok(())
    }
}
