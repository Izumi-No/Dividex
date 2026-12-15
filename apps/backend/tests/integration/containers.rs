//! Testcontainers setup for integration tests
//!
//! Provides PostgreSQL, Valkey, and OpenBao containers for testing.

// Shared test harness: not every helper is used by every integration test.
#![allow(dead_code)]

use base64::Engine;
use redis::aio::ConnectionManager;
use sqlx::PgPool;
use std::time::Duration;
use testcontainers::{
    ContainerAsync, GenericImage, ImageExt,
    core::{ContainerPort, WaitFor},
    runners::AsyncRunner,
};
use tokio::time::sleep;

/// Container ports for test access
pub struct ContainerPorts {
    pub postgres: u16,
    pub valkey: u16,
    pub openbao: u16,
}

/// Test infrastructure containers
pub struct TestContainers {
    pub postgres: ContainerAsync<GenericImage>,
    pub valkey: ContainerAsync<GenericImage>,
    pub openbao: ContainerAsync<GenericImage>,
    pub pg_pool: PgPool,
    pub valkey_manager: ConnectionManager,
    pub ports: ContainerPorts,
}

impl TestContainers {
    /// Start all test containers and initialize connections
    pub async fn new() -> anyhow::Result<Self> {
        // PostgreSQL - use random host port (0 = Docker assigns random port)
        let postgres = GenericImage::new("postgres", "17-alpine")
            .with_exposed_port(ContainerPort::Tcp(5432))
            .with_wait_for(WaitFor::message_on_stdout(
                "database system is ready to accept connections",
            ))
            .with_env_var("POSTGRES_USER", "postgres")
            .with_env_var("POSTGRES_PASSWORD", "postgres")
            .with_env_var("POSTGRES_DB", "postgres")
            .with_env_var("POSTGRES_HOST_AUTH_METHOD", "trust")
            .with_startup_timeout(Duration::from_secs(120))
            .start()
            .await?;

        // Wait for postgres to fully initialize after container startup
        sleep(Duration::from_secs(10)).await;

        let pg_port = postgres.get_host_port_ipv4(5432).await?;
        let database_url = format!(
            "postgres://postgres:postgres@127.0.0.1:{}/postgres",
            pg_port
        );

        // Retry connecting to postgres as it may not be ready yet
        let pg_pool = loop {
            match PgPool::connect(&database_url).await {
                Ok(pool) => break pool,
                Err(e) => {
                    eprintln!("Postgres connection attempt failed: {}, retrying...", e);
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            }
        };
        sqlx::migrate!("./migrations").run(&pg_pool).await?;

        // Valkey - use random host port (no password by default)
        let valkey = GenericImage::new("valkey/valkey", "9.2.2-alpine")
            .with_exposed_port(ContainerPort::Tcp(6379))
            .with_env_var("VALKEY_PASSWORD", "")
            .start()
            .await?;

        let valkey_port = valkey.get_host_port_ipv4(6379).await?;
        let valkey_url = format!("redis://127.0.0.1:{}", valkey_port);
        let valkey_client = redis::Client::open(valkey_url)?;
        let valkey_manager = ConnectionManager::new(valkey_client).await?;

        // OpenBao - use random host port
        let openbao = GenericImage::new("openbao/openbao", "2.7.3")
            .with_exposed_port(ContainerPort::Tcp(8200))
            .with_env_var("BAO_DEV_ROOT_TOKEN_ID", "root")
            .with_env_var("BAO_DEV_LISTEN_ADDRESS", "0.0.0.0:8200")
            .start()
            .await?;

        let bao_port = openbao.get_host_port_ipv4(8200).await?;

        // Wait for OpenBao to be fully ready
        sleep(Duration::from_secs(2)).await;

        // Initialize PASETO keys in OpenBao
        let vault_addr = format!("http://127.0.0.1:{}", bao_port);
        let client = reqwest::Client::new();
        let key_bytes: [u8; 32] = rand::random();
        let key = base64::engine::general_purpose::STANDARD.encode(key_bytes);
        let secret = serde_json::json!({
            "data": {
                "key": key,
                "created_at": chrono::Utc::now().to_rfc3339(),
                "version": 1
            }
        });

        client
            .post(format!(
                "{}/v1/secret/data/identity/paseto-keys",
                vault_addr
            ))
            .header("X-Vault-Token", "root")
            .json(&secret)
            .send()
            .await?;

        // Set environment variables for the test
        unsafe {
            std::env::set_var("VAULT_ADDR", &vault_addr);
            std::env::set_var("VAULT_TOKEN", "root");
            std::env::set_var("VAULT_MOUNT_PATH", "secret");
            std::env::set_var("VAULT_SECRET_PATH", "identity/paseto-keys");
        }

        Ok(Self {
            postgres,
            valkey,
            openbao,
            pg_pool,
            valkey_manager,
            ports: ContainerPorts {
                postgres: pg_port,
                valkey: valkey_port,
                openbao: bao_port,
            },
        })
    }

    /// Get database URL for the test
    pub fn database_url(&self) -> String {
        format!(
            "postgres://postgres:postgres@127.0.0.1:{}/postgres",
            self.ports.postgres
        )
    }

    /// Get Valkey URL for the test
    pub fn valkey_url(&self) -> String {
        format!("redis://127.0.0.1:{}", self.ports.valkey)
    }

    /// Get Vault address for the test
    pub fn vault_addr(&self) -> String {
        format!("http://127.0.0.1:{}", self.ports.openbao)
    }
}
