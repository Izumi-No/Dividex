//! Observability module: metrics, tracing, logging, health checks
//!
//! This module is feature-gated behind the "observability" feature.
//! When disabled, all functions become no-ops.

#[cfg(feature = "observability")]
pub mod health;
#[cfg(feature = "observability")]
pub mod logging;
#[cfg(feature = "observability")]
pub mod metrics;
#[cfg(feature = "observability")]
pub mod middleware;
#[cfg(feature = "observability")]
pub mod tracing;

// Re-export public functions
#[cfg(feature = "observability")]
pub use health::health_routes;
#[cfg(feature = "observability")]
pub use metrics::{
    init_metrics, record_auth_operation, record_db_query, record_http_request, record_valkey_event,
    record_vault_operation, set_active_sessions, set_total_users,
};
#[cfg(feature = "observability")]
pub use middleware::metrics_middleware;
#[cfg(feature = "observability")]
pub use tracing::{init_tracing, init_tracing_with_otlp, shutdown_tracing};

#[cfg(not(feature = "observability"))]
mod noop {
    use std::time::Duration;

    pub fn init_metrics() {}
    pub fn init_tracing(_service_name: &str) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn init_tracing_with_otlp(_service_name: &str) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn shutdown_tracing() {}
    pub fn record_http_request(_method: &str, _path: &str, _status: u16, _duration: Duration) {}
    pub fn record_auth_operation(_operation: &str, _success: bool, _duration: Duration) {}
    pub fn record_db_query(_query: &str, _success: bool, _duration: Duration) {}
    pub fn record_valkey_event(_success: bool, _retries: u32, _duration: Duration) {}
    pub fn record_vault_operation(_operation: &str, _success: bool, _duration: Duration) {}
    pub fn set_active_sessions(_count: usize) {}
    pub fn set_total_users(_count: usize) {}
    pub fn health_routes() -> axum::Router {
        axum::Router::new()
    }
    pub async fn metrics_middleware(
        request: axum::http::Request<axum::body::Body>,
        next: axum::middleware::Next,
    ) -> axum::response::Response {
        next.run(request).await
    }
}

#[cfg(not(feature = "observability"))]
pub use noop::*;
