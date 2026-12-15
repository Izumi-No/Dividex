//! OpenTelemetry tracing setup for Jaeger/Tempo
//!
//! This module is only compiled when the "observability" feature is enabled.
//! 
//! Note: OTLP export is disabled due to API instability. Use tracing-subscriber JSON output
//! which can be scraped by Promtail/Loki or forwarded to OTLP collector via agent.

#[cfg(feature = "observability")]
use {
    tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, Layer},
    std::sync::OnceLock,
};

#[cfg(feature = "observability")]
static TRACER_PROVIDER: OnceLock<()> = OnceLock::new();

/// Initialize tracing with JSON formatting
///
/// Configuration via environment variables:
/// - `OTEL_EXPORTER_OTLP_ENDPOINT` - OTLP endpoint (default: http://localhost:4317)
/// - `OTEL_TRACE_SAMPLE_RATE` - Trace sampling rate 0.0-1.0 (default: 0.1)
/// - `OTEL_SERVICE_NAME` - Service name (default: dividex-identity)
#[cfg(feature = "observability")]
pub fn init_tracing(_service_name: &str) -> anyhow::Result<()> {
    // JSON formatting for structured logging
    let fmt_layer = tracing_subscriber::fmt::layer()
        .json()
        .with_current_span(true)
        .with_span_list(true)
        .with_timer(tracing_subscriber::fmt::time::UtcTime::rfc_3339());

    tracing_subscriber::registry()
        .with(fmt_layer.with_filter(EnvFilter::from_default_env()))
        .init();

    TRACER_PROVIDER.set(()).ok();
    Ok(())
}

/// Initialize tracing with OTLP exporter (requires opentelemetry_otlp feature)
/// This is a placeholder - implement when OTLP API stabilizes
#[cfg(feature = "observability")]
pub fn init_tracing_with_otlp(_service_name: &str) -> anyhow::Result<()> {
    // TODO: Implement when opentelemetry-otlp API stabilizes
    init_tracing(_service_name)
}

/// Shutdown tracer provider (call on application shutdown)
#[cfg(feature = "observability")]
pub fn shutdown_tracing() {
    if TRACER_PROVIDER.get().is_some() {
        // No-op for now
    }
}

/// No-op when observability feature is disabled
#[cfg(not(feature = "observability"))]
pub fn init_tracing(_service_name: &str) -> anyhow::Result<()> {
    Ok(())
}

#[cfg(not(feature = "observability"))]
pub fn init_tracing_with_otlp(_service_name: &str) -> anyhow::Result<()> {
    Ok(())
}

#[cfg(not(feature = "observability"))]
pub fn shutdown_tracing() {}