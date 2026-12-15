# ADR-008: Feature-Gated Dependencies

## Status
Accepted

## Date
2026-12-13

## Context
The backend crate has optional dependencies that are not needed for all build scenarios:
- Observability stack (OpenTelemetry, Prometheus, tracing) — heavy, slow to compile
- OpenAPI/Swagger (utoipa, swagger-ui) — only needed for docs generation
- Configuration (config crate, YAML) — only needed when running with config files

Compiling all dependencies for every build (CI, dev, test) wastes time and bandwidth.

## Decision
**Feature-gated dependencies** in `Cargo.toml` with four profiles.

### Features
```toml
[features]
default = ["observability", "api-docs"]
# Observability stack (metrics, tracing, health checks)
observability = [
    "dep:opentelemetry",
    "dep:opentelemetry_sdk",
    "dep:opentelemetry-otlp",
    "dep:opentelemetry-prometheus",
    "dep:tracing-opentelemetry",
    "dep:metrics",
    "dep:metrics-exporter-prometheus",
    "dep:metrics-util",
    "dep:tower-http",
    "tower-http/trace",
    "tower-http/metrics",
    "dep:tower",
    "dep:lazy_static",
]
# OpenAPI/Swagger documentation
api-docs = [
    "dep:utoipa",
    "dep:utoipa-swagger-ui",
    "dep:schemars",
]
# Configuration management (YAML/env)
config = ["dep:config"]
# Full stack for production binary
full = ["observability", "api-docs", "config"]
```

### Usage
```bash
# Minimal build (fastest) - no observability, no docs, no config
cargo build -p backend --no-default-features

# Default (dev) - observability + api-docs
cargo build -p backend

# Production - all features
cargo build -p backend --features full

# CI unit tests - minimal
cargo test -p backend --no-default-features --lib

# CI contract tests - needs api-docs
cargo test -p backend --test mod --features api-docs

# Local dev with config
cargo run -p backend --features config
```

### Conditional Compilation in Code
```rust
// main.rs
#[cfg(feature = "observability")]
use backend::observability::{init_tracing, init_metrics, health::health_routes};

#[cfg(feature = "config")]
use backend::config::settings::Settings;

#[cfg(feature = "observability")]
let app = app.layer(metrics_middleware).layer(trace_layer());

#[cfg(feature = "config")]
let settings = Settings::new()?;
```

## Consequences

### Positive
- **Faster CI**: Unit tests compile in ~30s vs ~2min with full features
- **Smaller binaries**: Minimal builds exclude heavy deps (OpenTelemetry ~50MB)
- **Explicit opt-in**: Features document what's optional
- **Dev flexibility**: Run without config files, without observability

### Negative
- **Conditional compilation complexity**: `#[cfg]` scattered in code
- **Feature combination testing**: Must test `full` in CI to catch conflicts
- **Documentation drift**: Features must be kept in sync with actual usage

## Implementation
- **Cargo.toml**: Features defined as above
- **main.rs**: All optional setup behind `#[cfg(feature = "...")]`
- **CI**: Jobs test different feature combinations
- **Dockerfile**: Builds with `--features full` for production image

## Related
- `apps/backend/Cargo.toml`
- `.github/workflows/ci.yml` (feature-specific jobs)
- `apps/backend/src/main.rs` (conditional imports)