use crate::modules::billing::application::ports::EventPublishError;
use crate::modules::billing::application::ports::EventPublisher;
use crate::modules::billing::domain::events::DomainEvent;
use async_trait::async_trait;
use redis::{Client, aio::ConnectionManager, cmd};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tracing::{debug, error, warn};

pub struct ValkeyEventPublisher {
    conn: Arc<Mutex<ConnectionManager>>,
    stream_key: String,
    max_retries: u32,
    base_backoff: Duration,
    dead_letter_key: String,
}

impl ValkeyEventPublisher {
    pub async fn new(
        valkey_url: &str,
        stream_key: String,
        max_retries: u32,
        base_backoff_ms: u64,
    ) -> Result<Self, EventPublishError> {
        let client = Client::open(valkey_url)
            .map_err(|e| EventPublishError::Publish(format!("Valkey client error: {}", e)))?;
        let conn = ConnectionManager::new(client)
            .await
            .map_err(|e| EventPublishError::Publish(format!("Valkey connection error: {}", e)))?;

        let dead_letter_key = format!("{}:dlq", stream_key);

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            stream_key,
            max_retries,
            base_backoff: Duration::from_millis(base_backoff_ms),
            dead_letter_key,
        })
    }

    async fn publish_with_retry(&self, event: &DomainEvent) -> Result<(), EventPublishError> {
        let payload = serde_json::to_string(event).map_err(EventPublishError::Serialization)?;

        let mut last_error = None;

        for attempt in 0..=self.max_retries {
            let mut conn = self.conn.lock().await;

            // Use cmd to execute XADD
            let result: redis::RedisResult<()> = cmd("XADD")
                .arg(&self.stream_key)
                .arg("*")
                .arg("event_type")
                .arg(event.event_type())
                .arg("aggregate_type")
                .arg(event.aggregate_type())
                .arg("aggregate_id")
                .arg(event.aggregate_id().to_string())
                .arg("payload")
                .arg(&payload)
                .query_async(&mut *conn)
                .await;

            match result {
                Ok(_) => {
                    debug!(
                        "Published event {} to stream {}",
                        event.event_type(),
                        self.stream_key
                    );
                    return Ok(());
                }
                Err(e) => {
                    last_error = Some(e);
                    if attempt < self.max_retries {
                        let backoff = self.base_backoff * 2_u32.pow(attempt);
                        warn!(
                            "Failed to publish event (attempt {}/{}), retrying in {:?}: {}",
                            attempt + 1,
                            self.max_retries + 1,
                            backoff,
                            last_error.as_ref().unwrap()
                        );
                        // Lock is automatically released when conn goes out of scope
                        tokio::time::sleep(backoff).await;
                    }
                }
            }
        }

        // All retries failed, send to dead letter queue
        self.send_to_dead_letter(event, last_error.unwrap()).await?;

        Err(EventPublishError::Publish(format!(
            "Failed to publish event after {} retries",
            self.max_retries + 1
        )))
    }

    async fn send_to_dead_letter(
        &self,
        event: &DomainEvent,
        error: redis::RedisError,
    ) -> Result<(), EventPublishError> {
        let payload = serde_json::to_string(event).map_err(EventPublishError::Serialization)?;

        let dlq_payload = serde_json::json!({
            "event": payload,
            "error": error.to_string(),
            "failed_at": chrono::Utc::now().to_rfc3339(),
            "stream_key": self.stream_key,
        })
        .to_string();

        let mut conn = self.conn.lock().await;
        cmd("XADD")
            .arg(&self.dead_letter_key)
            .arg("*")
            .arg("payload")
            .arg(dlq_payload)
            .query_async::<()>(&mut *conn)
            .await
            .map_err(|e| EventPublishError::Publish(format!("Failed to write to DLQ: {}", e)))?;

        error!(
            "Event {} sent to dead letter queue: {}",
            event.event_type(),
            error
        );
        Ok(())
    }
}

#[async_trait]
impl EventPublisher for ValkeyEventPublisher {
    async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError> {
        for event in events {
            self.publish_with_retry(&event).await?;
        }
        Ok(())
    }
}
