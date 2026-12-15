//! Structured JSON logging with trace correlation
//!
//! This module is only compiled when the "observability" feature is enabled.

#[cfg(feature = "observability")]
use {
    opentelemetry::Context,
    opentelemetry::trace::TraceContextExt,
    serde::Serialize,
    std::fmt::Debug,
    tracing::field::{Field, Visit},
};

#[cfg(feature = "observability")]
#[derive(Serialize, Default)]
pub struct JsonFields {
    #[serde(flatten)]
    fields: serde_json::Map<String, serde_json::Value>,
}

#[cfg(feature = "observability")]
impl JsonFields {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert<T: Serialize>(&mut self, key: &str, value: T) {
        if let Ok(v) = serde_json::to_value(value) {
            self.fields.insert(key.to_string(), v);
        }
    }

    pub fn into_json(self) -> serde_json::Value {
        serde_json::Value::Object(self.fields)
    }
}

#[cfg(feature = "observability")]
impl Visit for JsonFields {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.fields.insert(
            field.name().to_string(),
            serde_json::json!(format!("{:?}", value)),
        );
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.fields
            .insert(field.name().to_string(), serde_json::json!(value));
    }
}

/// Extract trace context from current OpenTelemetry context for logging
#[cfg(feature = "observability")]
pub fn current_trace_context() -> Option<(String, String)> {
    let ctx = Context::current();
    let span_ref = ctx.span();
    let span_ctx = span_ref.span_context();

    if span_ctx.is_valid() {
        let trace_id = span_ctx.trace_id().to_string();
        let span_id = span_ctx.span_id().to_string();
        Some((trace_id, span_id))
    } else {
        None
    }
}

#[cfg(not(feature = "observability"))]
pub fn current_trace_context() -> Option<(String, String)> {
    None
}
