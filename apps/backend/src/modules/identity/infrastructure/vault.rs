use crate::modules::identity::application::handlers::auth_handler::PasetoKeys;
use crate::modules::identity::application::ports::vault::{
    StoredPasetoKeys, VaultClient, VaultError,
};
use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose};
use reqwest::Client as HttpClient;
use rusty_paseto::prelude::*;
use std::time::Duration;

pub struct OpenBaoClient {
    client: HttpClient,
    base_url: String,
    token: String,
    mount_path: String,
    secret_path: String,
}

impl OpenBaoClient {
    pub fn new(
        address: &str,
        token: &str,
        mount_path: &str,
        secret_path: &str,
    ) -> Result<Self, VaultError> {
        let client = HttpClient::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| VaultError::Connection(e.to_string()))?;

        Ok(Self {
            client,
            base_url: address.trim_end_matches('/').to_string(),
            token: token.to_string(),
            mount_path: mount_path.to_string(),
            secret_path: secret_path.to_string(),
        })
    }

    pub async fn from_env() -> Result<Self, VaultError> {
        let address =
            std::env::var("VAULT_ADDR").unwrap_or_else(|_| "http://127.0.0.1:8200".to_string());
        let token = std::env::var("VAULT_TOKEN")
            .map_err(|_| VaultError::Connection("VAULT_TOKEN not set".to_string()))?;
        let mount_path = std::env::var("VAULT_MOUNT_PATH").unwrap_or_else(|_| "secret".to_string());
        let secret_path = std::env::var("VAULT_SECRET_PATH")
            .unwrap_or_else(|_| "identity/paseto-keys".to_string());

        Self::new(&address, &token, &mount_path, &secret_path)
    }

    fn secret_url(&self) -> String {
        format!(
            "{}/v1/{}/data/{}",
            self.base_url, self.mount_path, self.secret_path
        )
    }
}

#[async_trait]
impl VaultClient for OpenBaoClient {
    async fn get_paseto_keys(&self) -> Result<PasetoKeys, VaultError> {
        let url = self.secret_url();

        let response = self
            .client
            .get(&url)
            .header("X-Vault-Token", &self.token)
            .send()
            .await
            .map_err(|e| VaultError::Vault(format!("request failed: {}", e)))?;

        let status = response.status();
        if status == 404 {
            return Err(VaultError::NotFound(format!("secret not found at {}", url)));
        }
        if status == 403 {
            return Err(VaultError::PermissionDenied("access denied".to_string()));
        }
        if !status.is_success() {
            return Err(VaultError::Vault(format!("vault error: {}", status)));
        }

        let json: serde_json::Value = response
            .json()
            .await
            .map_err(|e| VaultError::Vault(format!("json parse failed: {}", e)))?;

        let data = json
            .get("data")
            .and_then(|d| d.get("data"))
            .ok_or_else(|| VaultError::Vault("invalid response format".to_string()))?;

        let stored: StoredPasetoKeys =
            serde_json::from_value(data.clone()).map_err(VaultError::Serialization)?;

        let key_bytes = general_purpose::STANDARD
            .decode(&stored.key)
            .map_err(|e| VaultError::Vault(format!("base64 decode failed: {}", e)))?;

        if key_bytes.len() != 32 {
            return Err(VaultError::Vault(format!(
                "invalid key length: expected 32 bytes, got {}",
                key_bytes.len()
            )));
        }

        let mut key_array = [0u8; 32];
        key_array.copy_from_slice(&key_bytes);

        let symmetric_key = PasetoSymmetricKey::<V4, Local>::from(Key::from(key_array));

        Ok(PasetoKeys::new(symmetric_key))
    }

    async fn store_paseto_keys(&self, _keys: &PasetoKeys) -> Result<(), VaultError> {
        Err(VaultError::Vault(
            "use rotate_paseto_keys to generate and store new keys".to_string(),
        ))
    }

    async fn rotate_paseto_keys(&self) -> Result<PasetoKeys, VaultError> {
        let symmetric_key = PasetoSymmetricKey::<V4, Local>::from(
            Key::<32>::try_new_random()
                .map_err(|e| VaultError::Vault(format!("key generation failed: {}", e)))?,
        );

        let key_bytes = symmetric_key.as_ref();

        let stored = StoredPasetoKeys {
            key: general_purpose::STANDARD.encode(key_bytes),
            created_at: time::OffsetDateTime::now_utc(),
            version: 1,
        };

        let secret_json = serde_json::json!({ "data": stored });
        let url = self.secret_url();

        let response = self
            .client
            .post(&url)
            .header("X-Vault-Token", &self.token)
            .json(&secret_json)
            .send()
            .await
            .map_err(|e| VaultError::Vault(format!("request failed: {}", e)))?;

        let status = response.status();
        if status == 403 {
            return Err(VaultError::PermissionDenied("access denied".to_string()));
        }
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(VaultError::Vault(format!(
                "vault error: {} - {}",
                status, text
            )));
        }

        Ok(PasetoKeys::new(symmetric_key))
    }
}
