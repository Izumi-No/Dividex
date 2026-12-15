use crate::modules::billing::application::ports::{
    EventPublishError, EventPublisher,
    TransactionalEventPublisher as TransactionalEventPublisherPort,
};
use crate::modules::billing::domain::events::DomainEvent;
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
            .bind("billing")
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
        use crate::modules::billing::domain::events::DomainEvent;
        match event {
            DomainEvent::BillCreated {
                bill_id,
                household_id,
                bill_type_id,
                category,
                total_amount,
                created_by,
                occurred_at,
            } => Ok((
                "bill".to_string(),
                bill_id.to_string(),
                "bill.created".to_string(),
                serde_json::json!({
                    "bill_id": bill_id.to_string(),
                    "household_id": household_id.to_string(),
                    "bill_type_id": bill_type_id.map(|id| id.to_string()),
                    "category": category.to_string(),
                    "total_amount_cents": total_amount.cents(),
                    "created_by": created_by.to_string(),
                    "occurred_at": occurred_at.to_string(),
                }),
            )),
            DomainEvent::BillConfirmed {
                bill_id,
                household_id,
                confirmed_by,
                occurred_at,
            } => Ok((
                "bill".to_string(),
                bill_id.to_string(),
                "bill.confirmed".to_string(),
                serde_json::json!({
                    "bill_id": bill_id.to_string(),
                    "household_id": household_id.to_string(),
                    "confirmed_by": confirmed_by.to_string(),
                    "occurred_at": occurred_at.to_string(),
                }),
            )),
            DomainEvent::BillSettled {
                bill_id,
                household_id,
                settled_by,
                occurred_at,
            } => Ok((
                "bill".to_string(),
                bill_id.to_string(),
                "bill.settled".to_string(),
                serde_json::json!({
                    "bill_id": bill_id.to_string(),
                    "household_id": household_id.to_string(),
                    "settled_by": settled_by.to_string(),
                    "occurred_at": occurred_at.to_string(),
                }),
            )),
            DomainEvent::BillSplitRecalculated {
                bill_id,
                household_id,
                recalculated_by,
                occurred_at,
            } => Ok((
                "bill".to_string(),
                bill_id.to_string(),
                "bill.split_recalculated".to_string(),
                serde_json::json!({
                    "bill_id": bill_id.to_string(),
                    "household_id": household_id.to_string(),
                    "recalculated_by": recalculated_by.to_string(),
                    "occurred_at": occurred_at.to_string(),
                }),
            )),
            DomainEvent::BillItemAdded {
                bill_id,
                item_id,
                description,
                amount,
                added_by,
                occurred_at,
            } => Ok((
                "bill_item".to_string(),
                item_id.to_string(),
                "bill.item_added".to_string(),
                serde_json::json!({
                    "bill_id": bill_id.to_string(),
                    "item_id": item_id.to_string(),
                    "description": description,
                    "amount_cents": amount.cents(),
                    "added_by": added_by.to_string(),
                    "occurred_at": occurred_at.to_string(),
                }),
            )),
            DomainEvent::BillTypeCreated {
                bill_type_id,
                household_id,
                category,
                created_by,
                occurred_at,
            } => Ok((
                "bill_type".to_string(),
                bill_type_id.to_string(),
                "bill_type.created".to_string(),
                serde_json::json!({
                    "bill_type_id": bill_type_id.to_string(),
                    "household_id": household_id.to_string(),
                    "category": category.to_string(),
                    "created_by": created_by.to_string(),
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
