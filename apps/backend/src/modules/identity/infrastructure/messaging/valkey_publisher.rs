use crate::modules::identity::application::ports::event_publisher::{
    EventPublishError, EventPublisher,
};
use crate::modules::identity::domain::DomainEvent;
use async_trait::async_trait;
use redis::{Client, RedisError, aio::ConnectionManager};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::time::timeout;
use tracing::{error, warn};

pub struct ValkeyEventPublisher {
    conn: Arc<Mutex<ConnectionManager>>,
    stream_key: String,
    max_retries: u32,
    base_backoff: Duration,
    dead_letter_key: String,
}

impl ValkeyEventPublisher {
    pub fn new(conn: ConnectionManager, stream_key: impl Into<String>) -> Self {
        let stream_key = stream_key.into();
        Self {
            conn: Arc::new(Mutex::new(conn)),
            stream_key: stream_key.clone(),
            max_retries: 3,
            base_backoff: Duration::from_millis(100),
            dead_letter_key: format!("{stream_key}:dead_letter"),
        }
    }

    pub fn with_retry_config(mut self, max_retries: u32, base_backoff: Duration) -> Self {
        self.max_retries = max_retries;
        self.base_backoff = base_backoff;
        self
    }

    async fn publish_with_retry(&self, event: &DomainEvent) -> Result<(), EventPublishError> {
        let payload = serde_json::to_value(event).map_err(EventPublishError::Serialization)?;

        let event_type = event.event_type();
        let aggregate_id = event.aggregate_id().to_string();
        let aggregate_type = event.aggregate_type();

        let mut last_error = None;

        for attempt in 0..=self.max_retries {
            let mut conn = self.conn.lock().await;
            let result: Result<redis::Value, RedisError> = redis::cmd("XADD")
                .arg(&self.stream_key)
                .arg("*")
                .arg("event_type")
                .arg(event_type)
                .arg("aggregate_type")
                .arg(aggregate_type)
                .arg("aggregate_id")
                .arg(aggregate_id.as_str())
                .arg("payload")
                .arg(payload.to_string())
                .query_async(&mut *conn)
                .await;

            match result {
                Ok(_) => return Ok(()),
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
                        tokio::time::sleep(backoff).await;
                    }
                }
            }
        }

        self.write_dead_letter(event, &payload, last_error.as_ref().unwrap())
            .await;

        Err(EventPublishError::Publish(format!(
            "failed after {} retries: {}",
            self.max_retries + 1,
            last_error.unwrap()
        )))
    }

    async fn write_dead_letter(&self, event: &DomainEvent, payload: &Value, error: &RedisError) {
        let mut conn = self.conn.lock().await;
        let _: Result<redis::Value, RedisError> = redis::cmd("XADD")
            .arg(&self.dead_letter_key)
            .arg("*")
            .arg("event_type")
            .arg(event.event_type())
            .arg("aggregate_type")
            .arg(event.aggregate_type())
            .arg("aggregate_id")
            .arg(event.aggregate_id().to_string())
            .arg("payload")
            .arg(payload.to_string())
            .arg("error")
            .arg(error.to_string())
            .arg("failed_at")
            .arg(chrono::Utc::now().to_rfc3339())
            .query_async(&mut *conn)
            .await;
        drop(conn);

        error!(
            "Event moved to dead letter queue: stream={}, event_type={}, aggregate_id={}",
            self.dead_letter_key,
            event.event_type(),
            event.aggregate_id()
        );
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

pub struct ValkeyEventPublisherBuilder {
    url: String,
    stream_key: String,
    max_retries: u32,
    base_backoff: Duration,
    connect_timeout: Duration,
}

impl ValkeyEventPublisherBuilder {
    pub fn new(url: impl Into<String>, stream_key: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            stream_key: stream_key.into(),
            max_retries: 3,
            base_backoff: Duration::from_millis(100),
            connect_timeout: Duration::from_secs(5),
        }
    }

    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    pub fn base_backoff(mut self, base_backoff: Duration) -> Self {
        self.base_backoff = base_backoff;
        self
    }

    pub fn connect_timeout(mut self, connect_timeout: Duration) -> Self {
        self.connect_timeout = connect_timeout;
        self
    }

    pub async fn build(self) -> Result<ValkeyEventPublisher, EventPublishError> {
        let client = Client::open(self.url.as_str()).map_err(|e| {
            EventPublishError::Publish(format!("failed to create redis client: {}", e))
        })?;

        let conn = timeout(self.connect_timeout, ConnectionManager::new(client))
            .await
            .map_err(|_| EventPublishError::Publish("connection timeout".to_string()))?
            .map_err(|e| {
                EventPublishError::Publish(format!("failed to create connection manager: {}", e))
            })?;

        Ok(ValkeyEventPublisher::new(conn, self.stream_key)
            .with_retry_config(self.max_retries, self.base_backoff))
    }
}
