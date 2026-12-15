//! Health check endpoints for Kubernetes readiness/liveness
//!
//! This module is only compiled when the "observability" feature is enabled.

#[cfg(feature = "observability")]
use {
    crate::modules::identity::application::ports::vault::VaultClient,
    crate::modules::identity::infrastructure::vault::OpenBaoClient,
    axum::{Router, response::Json, routing::get},
    redis::aio::ConnectionManager,
    serde::Serialize,
    sqlx::PgPool,
    std::sync::Arc,
};

#[cfg(feature = "observability")]
#[derive(Serialize)]
pub struct HealthResponse {
    status: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    checks: Vec<Check>,
}

#[cfg(feature = "observability")]
#[derive(Serialize)]
pub struct Check {
    name: String,
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    latency_ms: Option<u128>,
}

#[cfg(feature = "observability")]
pub fn health_routes(
    pg_pool: Arc<PgPool>,
    valkey: Arc<ConnectionManager>,
    vault: Arc<OpenBaoClient>,
) -> Router {
    Router::new()
        .route("/health/live", get(liveness))
        .route(
            "/health/ready",
            get(move || readiness(pg_pool, valkey, vault)),
        )
        .route("/health/startup", get(startup))
}

#[cfg(feature = "observability")]
async fn liveness() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".into(),
        checks: vec![],
    })
}

#[cfg(feature = "observability")]
async fn readiness(
    pg_pool: Arc<PgPool>,
    valkey: Arc<ConnectionManager>,
    vault: Arc<OpenBaoClient>,
) -> Json<HealthResponse> {
    let mut checks = Vec::with_capacity(3);

    // PostgreSQL
    let start = std::time::Instant::now();
    let pg_status = match sqlx::query("SELECT 1").execute(&*pg_pool).await {
        Ok(_) => ("ok", None),
        Err(e) => ("fail", Some(e.to_string())),
    };
    checks.push(Check {
        name: "postgres".into(),
        status: pg_status.0.into(),
        detail: pg_status.1,
        latency_ms: Some(start.elapsed().as_millis()),
    });

    // Valkey
    let start = std::time::Instant::now();
    let mut valkey_conn = (*valkey).to_owned();
    let valkey_status = match redis::cmd("PING")
        .query_async::<String>(&mut valkey_conn)
        .await
    {
        Ok(_) => ("ok", None),
        Err(e) => ("fail", Some(e.to_string())),
    };
    checks.push(Check {
        name: "valkey".into(),
        status: valkey_status.0.into(),
        detail: valkey_status.1,
        latency_ms: Some(start.elapsed().as_millis()),
    });

    // Vault
    let start = std::time::Instant::now();
    let vault_status = match vault.get_paseto_keys().await {
        Ok(_) => ("ok", None),
        Err(e) => ("fail", Some(e.to_string())),
    };
    checks.push(Check {
        name: "vault".into(),
        status: vault_status.0.into(),
        detail: vault_status.1,
        latency_ms: Some(start.elapsed().as_millis()),
    });

    let all_ok = checks.iter().all(|c| c.status == "ok");
    Json(HealthResponse {
        status: if all_ok { "ok" } else { "degraded" }.into(),
        checks,
    })
}

#[cfg(feature = "observability")]
async fn startup() -> Json<HealthResponse> {
    // Could verify migrations are applied
    Json(HealthResponse {
        status: "ok".into(),
        checks: vec![],
    })
}

#[cfg(not(feature = "observability"))]
pub fn health_routes() -> axum::Router {
    axum::Router::new()
}
