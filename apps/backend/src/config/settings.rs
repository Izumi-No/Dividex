//! Configuration settings with YAML and environment variable support
//!
//! This module is only compiled when the "config" feature is enabled.

#[cfg(feature = "config")]
use {
    config::{Config, Environment, File},
    serde::Deserialize,
    time::Duration,
    anyhow::Result,
};

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct Settings {
    pub server: ServerSettings,
    pub database: DatabaseSettings,
    pub valkey: ValkeySettings,
    pub vault: VaultSettings,
    pub observability: ObservabilitySettings,
    pub auth: AuthSettings,
    pub billing: BillingSettings,
}

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct ServerSettings {
    pub host: String,
    pub port: u16,
}

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct DatabaseSettings {
    pub url: String,
    pub max_connections: u32,
}

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct ValkeySettings {
    pub url: String,
    pub stream_name: String,
    pub max_retries: u32,
    pub base_backoff_ms: u64,
}

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct VaultSettings {
    pub address: String,
    pub token: String,
    pub mount_path: String,
    pub secret_path: String,
}

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct ObservabilitySettings {
    pub otlp_endpoint: String,
    pub trace_sample_rate: f64,
    pub metrics_port: u16,
    pub log_level: String,
}

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct AuthSettings {
    pub access_token_ttl_secs: u64,
    pub refresh_token_ttl_secs: u64,
}

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct BillingSettings {
    pub tesseract: TesseractSettings,
    pub llm_vision: LlmVisionSettings,
    pub cache: CacheSettings,
}

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct TesseractSettings {
    pub language: String,
}

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct LlmVisionSettings {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub confidence_threshold: f32,
    pub ocr_weight: f32,
    pub nemotron_weight: f32,
    pub auto_create_threshold: f32,
}

#[cfg(feature = "config")]
#[derive(Debug, Deserialize, Clone)]
pub struct CacheSettings {
    pub ttl_hours: u64,
}

#[cfg(feature = "config")]
impl Settings {
    pub fn new() -> Result<Self> {
        let env = std::env::var("ENV").unwrap_or_else(|_| "development".into());
        
        let config = Config::builder()
            .add_source(File::with_name("config/default").required(false))
            .add_source(File::with_name(&format!("config/{}", env)).required(false))
            .add_source(Environment::with_prefix("DIVIDEX").separator("__"))
            .build()?;
        
        Ok(config.try_deserialize()?)
    }

    pub fn database_url(&self) -> &str {
        &self.database.url
    }

    pub fn valkey_url(&self) -> &str {
        &self.valkey.url
    }

    pub fn vault_address(&self) -> &str {
        &self.vault.address
    }

    pub fn access_token_ttl(&self) -> Duration {
        Duration::seconds(self.auth.access_token_ttl_secs as i64)
    }

    pub fn refresh_token_ttl(&self) -> Duration {
        Duration::seconds(self.auth.refresh_token_ttl_secs as i64)
    }
}