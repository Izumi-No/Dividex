use crate::modules::identity::application::handlers::auth_handler::PasetoKeys;
use async_trait::async_trait;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("vault connection error: {0}")]
    Connection(String),
    #[error("secret not found: {0}")]
    NotFound(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("vault error: {0}")]
    Vault(String),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

#[async_trait]
pub trait VaultClient: Send + Sync {
    async fn get_paseto_keys(&self) -> Result<PasetoKeys, VaultError>;
    async fn store_paseto_keys(&self, keys: &PasetoKeys) -> Result<(), VaultError>;
    async fn rotate_paseto_keys(&self) -> Result<PasetoKeys, VaultError>;
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StoredPasetoKeys {
    pub key: String, // base64 encoded 32-byte key
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: time::OffsetDateTime,
    pub version: u32,
}
