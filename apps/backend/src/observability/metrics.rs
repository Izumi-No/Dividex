//! Prometheus metrics for the identity module
//!
//! This module is only compiled when the "observability" feature is enabled.

#[cfg(feature = "observability")]
use {
    lazy_static::lazy_static,
    metrics::{counter, gauge, histogram},
    regex::Regex,
    std::time::Duration,
};

#[cfg(feature = "observability")]
lazy_static! {
    static ref PATH_NORMALIZER: Regex =
        Regex::new(r"/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").unwrap();
}

/// Initialize Prometheus metrics exporter
#[cfg(feature = "observability")]
pub fn init_metrics() {
    let builder = metrics_exporter_prometheus::PrometheusBuilder::new()
        .set_buckets(&[
            0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
        ])
        .expect("Failed to create Prometheus builder");
    builder
        .install()
        .expect("Failed to install Prometheus exporter");
}

/// No-op when observability feature is disabled
#[cfg(not(feature = "observability"))]
pub fn init_metrics() {}

// ===== PUBLIC MACROS =====

/// Record HTTP request metrics
#[macro_export]
macro_rules! record_http_request {
    ($method:expr, $path:expr, $status:expr, $duration:expr) => {
        #[cfg(feature = "observability")]
        $crate::observability::metrics::record_http_request($method, $path, $status, $duration)
    };
}

/// Record authentication operation metrics
#[macro_export]
macro_rules! record_auth_operation {
    ($op:expr, $result:expr, $duration:expr) => {
        #[cfg(feature = "observability")]
        $crate::observability::metrics::record_auth_operation($op, $result, $duration)
    };
}

/// Record database query metrics
#[macro_export]
macro_rules! record_db_query {
    ($query:expr, $result:expr, $duration:expr) => {
        #[cfg(feature = "observability")]
        $crate::observability::metrics::record_db_query($query, $result, $duration)
    };
}

/// Record Valkey event publishing metrics
#[macro_export]
macro_rules! record_valkey_event {
    ($result:expr, $retries:expr, $duration:expr) => {
        #[cfg(feature = "observability")]
        $crate::observability::metrics::record_valkey_event($result, $retries, $duration)
    };
}

/// Record Vault operation metrics
#[macro_export]
macro_rules! record_vault_operation {
    ($op:expr, $result:expr, $duration:expr) => {
        #[cfg(feature = "observability")]
        $crate::observability::metrics::record_vault_operation($op, $result, $duration)
    };
}

// ===== IMPLEMENTATION =====

#[cfg(feature = "observability")]
pub fn record_http_request(method: &str, path: &str, status: u16, duration: Duration) {
    let labels = [
        ("method", method.to_string()),
        ("path", normalize_path(path)),
        ("status", status.to_string()),
    ];
    counter!("http_requests_total", &labels).increment(1);
    histogram!("http_request_duration_seconds", &labels).record(duration.as_secs_f64());
}

#[cfg(feature = "observability")]
pub fn record_auth_operation(operation: &str, success: bool, duration: Duration) {
    let result = if success { "success" } else { "failure" };
    let labels = [
        ("operation", operation.to_string()),
        ("result", result.to_string()),
    ];
    counter!("auth_operations_total", &labels).increment(1);
    histogram!("auth_operation_duration_seconds", &labels).record(duration.as_secs_f64());
}

#[cfg(feature = "observability")]
pub fn record_db_query(query_type: &str, success: bool, duration: Duration) {
    let result = if success { "success" } else { "error" };
    let labels = [
        ("query", query_type.to_string()),
        ("result", result.to_string()),
    ];
    counter!("db_queries_total", &labels).increment(1);
    histogram!("db_query_duration_seconds", &labels).record(duration.as_secs_f64());
}

#[cfg(feature = "observability")]
pub fn record_valkey_event(success: bool, retries: u32, duration: Duration) {
    let result = if success { "success" } else { "failure" };
    let labels = [("result", result.to_string())];
    counter!("valkey_events_published_total", &labels).increment(1);
    if !success {
        counter!("valkey_events_dlq_total", &labels).increment(1);
    }
    histogram!("valkey_event_publish_duration_seconds", &labels).record(duration.as_secs_f64());
    gauge!("valkey_event_publish_retries", &labels).set(retries as f64);
}

#[cfg(feature = "observability")]
pub fn record_vault_operation(operation: &str, success: bool, duration: Duration) {
    let result = if success { "success" } else { "error" };
    let labels = [
        ("operation", operation.to_string()),
        ("result", result.to_string()),
    ];
    counter!("vault_operations_total", &labels).increment(1);
    histogram!("vault_operation_duration_seconds", &labels).record(duration.as_secs_f64());
}

#[cfg(feature = "observability")]
pub fn set_active_sessions(count: usize) {
    gauge!("sessions_active").set(count as f64);
}

#[cfg(feature = "observability")]
pub fn set_total_users(count: usize) {
    gauge!("users_total").set(count as f64);
}

#[cfg(feature = "observability")]
fn normalize_path(path: &str) -> String {
    PATH_NORMALIZER.replace_all(path, "/{id}").to_string()
}

#[cfg(not(feature = "observability"))]
pub fn record_http_request(
    _method: &str,
    _path: &str,
    _status: u16,
    _duration: std::time::Duration,
) {
}
#[cfg(not(feature = "observability"))]
pub fn record_auth_operation(_operation: &str, _success: bool, _duration: std::time::Duration) {}
#[cfg(not(feature = "observability"))]
pub fn record_db_query(_query: &str, _success: bool, _duration: std::time::Duration) {}
#[cfg(not(feature = "observability"))]
pub fn record_valkey_event(_success: bool, _retries: u32, _duration: std::time::Duration) {}
#[cfg(not(feature = "observability"))]
pub fn record_vault_operation(_operation: &str, _success: bool, _duration: std::time::Duration) {}
#[cfg(not(feature = "observability"))]
pub fn set_active_sessions(_count: usize) {}
#[cfg(not(feature = "observability"))]
pub fn set_total_users(_count: usize) {}
