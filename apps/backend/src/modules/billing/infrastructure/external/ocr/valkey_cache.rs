use crate::modules::billing::domain::services::{EnhancedOcrResult, OcrCache, OcrError};
use async_trait::async_trait;
use redis::{AsyncCommands, Client, aio::ConnectionManager};
use std::time::Duration;

pub struct ValkeyOcrCache {
    conn: ConnectionManager,
}

impl ValkeyOcrCache {
    pub async fn new(valkey_url: &str) -> Result<Self, OcrError> {
        let client = Client::open(valkey_url)
            .map_err(|e| OcrError::ProcessingFailed(format!("Valkey client error: {}", e)))?;
        let conn = ConnectionManager::new(client)
            .await
            .map_err(|e| OcrError::ProcessingFailed(format!("Valkey connection error: {}", e)))?;
        Ok(Self { conn })
    }
}

#[async_trait]
impl OcrCache for ValkeyOcrCache {
    async fn get(&self, key: &str) -> Result<Option<EnhancedOcrResult>, OcrError> {
        let mut conn = self.conn.clone();
        let value: Option<String> = conn
            .get(key)
            .await
            .map_err(|e| OcrError::ProcessingFailed(format!("Valkey GET error: {}", e)))?;

        match value {
            Some(json) => {
                let result: EnhancedOcrResult = serde_json::from_str(&json)
                    .map_err(|e| OcrError::ProcessingFailed(format!("JSON decode error: {}", e)))?;
                Ok(Some(result))
            }
            None => Ok(None),
        }
    }

    async fn set(
        &self,
        key: &str,
        value: &EnhancedOcrResult,
        ttl: Duration,
    ) -> Result<(), OcrError> {
        let mut conn = self.conn.clone();
        let json = serde_json::to_string(value)
            .map_err(|e| OcrError::ProcessingFailed(format!("JSON encode error: {}", e)))?;

        let _: () = conn
            .set_ex(key, json, ttl.as_secs())
            .await
            .map_err(|e| OcrError::ProcessingFailed(format!("Valkey SET error: {}", e)))?;

        Ok(())
    }
}
