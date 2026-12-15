//! Configuration management
//!
//! This module provides settings for the application.

#[cfg(feature = "config")]
pub mod settings;

#[cfg(feature = "config")]
pub use settings::Settings;

#[cfg(not(feature = "config"))]
mod settings_stub {
    use anyhow::Result;

    #[derive(Debug, Clone)]
    pub struct Settings {
        pub server: ServerSettings,
        pub database: DatabaseSettings,
        pub valkey: ValkeySettings,
        pub vault: VaultSettings,
        pub observability: ObservabilitySettings,
        pub auth: AuthSettings,
    }

    #[derive(Debug, Clone)]
    pub struct ServerSettings {
        pub host: String,
        pub port: u16,
    }
    #[derive(Debug, Clone)]
    pub struct DatabaseSettings {
        pub url: String,
        pub max_connections: u32,
    }
    #[derive(Debug, Clone)]
    pub struct ValkeySettings {
        pub url: String,
        pub stream_name: String,
        pub max_retries: u32,
        pub base_backoff_ms: u64,
    }
    #[derive(Debug, Clone)]
    pub struct VaultSettings {
        pub address: String,
        pub token: String,
        pub mount_path: String,
        pub secret_path: String,
    }
    #[derive(Debug, Clone)]
    pub struct ObservabilitySettings {
        pub otlp_endpoint: String,
        pub trace_sample_rate: f64,
        pub metrics_port: u16,
        pub log_level: String,
    }
    #[derive(Debug, Clone)]
    pub struct AuthSettings {
        pub access_token_ttl_secs: u64,
        pub refresh_token_ttl_secs: u64,
    }

    impl Settings {
        pub fn new() -> Result<Self> {
            Ok(Self {
                server: ServerSettings {
                    host: "0.0.0.0".into(),
                    port: 3000,
                },
                database: DatabaseSettings {
                    url: "postgres://postgres:postgres@127.0.0.1:5432/postgres".into(),
                    max_connections: 10,
                },
                valkey: ValkeySettings {
                    url: "redis://:valkey@127.0.0.1:6379".into(),
                    stream_name: "identity:events".into(),
                    max_retries: 3,
                    base_backoff_ms: 100,
                },
                vault: VaultSettings {
                    address: "http://127.0.0.1:8200".into(),
                    token: "root".into(),
                    mount_path: "secret".into(),
                    secret_path: "identity/paseto-keys".into(),
                },
                observability: ObservabilitySettings {
                    otlp_endpoint: "http://localhost:4317".into(),
                    trace_sample_rate: 0.1,
                    metrics_port: 9090,
                    log_level: "info".into(),
                },
                auth: AuthSettings {
                    access_token_ttl_secs: 15 * 60,
                    refresh_token_ttl_secs: 7 * 24 * 60 * 60,
                },
            })
        }
    }
}

#[cfg(not(feature = "config"))]
pub use settings_stub::Settings;
