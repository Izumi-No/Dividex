//! HTTP middleware for metrics and tracing
//!
//! This module is only compiled when the "observability" feature is enabled.

#[cfg(feature = "observability")]
use {
    crate::observability::metrics::record_http_request,
    axum::{
        extract::{MatchedPath, Request},
        middleware::Next,
        response::Response,
    },
    std::time::Instant,
};

#[cfg(feature = "observability")]
pub async fn metrics_middleware(request: Request, next: Next) -> Response {
    let start = Instant::now();
    let method = request.method().clone();
    let method_str = method.as_str();
    let path = request
        .extensions()
        .get::<MatchedPath>()
        .map(|p| p.as_str().to_string())
        .unwrap_or_else(|| "unknown".into());

    let response = next.run(request).await;

    let latency = start.elapsed();
    let status = response.status().as_u16();
    record_http_request(method_str, &path, status, latency);

    response
}

#[cfg(not(feature = "observability"))]
pub async fn metrics_middleware(
    request: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    next.run(request).await
}
