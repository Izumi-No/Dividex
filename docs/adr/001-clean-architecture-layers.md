# ADR-001: Clean Architecture Layer Boundaries

## Status
Accepted

## Date
2026-12-13

## Context
We need to enforce strict layer boundaries in the Dividex modular monolith to prevent:
- Domain logic leaking into infrastructure
- Direct database access from handlers
- Circular dependencies between modules
- Framework coupling in domain code

## Decision
We adopt a **four-layer Clean Architecture** with explicit import rules enforced via `cargo-deny` in CI.

### Layer Definitions

| Layer | Responsibility | Location |
|-------|---------------|----------|
| **Domain** | Pure business logic: value objects, aggregates, domain events, domain services, repository traits | `modules/{context}/domain/` |
| **Application** | Use cases (commands/queries), ports (traits), DTOs, application errors, handlers | `modules/{context}/application/` |
| **Infrastructure** | Concrete implementations: SQLx repos, Valkey publisher, OpenBao client, Argon2 hasher | `modules/{context}/infrastructure/` |
| **Interface** | HTTP routes, middleware, request/response DTOs, auth extractors | `modules/{context}/infrastructure/api/` |

### Import Rules (Enforced)

| Layer | CAN Import | CANNOT Import |
|-------|------------|---------------|
| **domain** | `std`, `serde`, `uuid`, `time`, `thiserror`, `regex`, `async-trait`, `rust_decimal`, `chrono` | `sqlx`, `axum`, `redis`, `reqwest`, `tokio`, `tracing`, `mockall`, `anyhow` |
| **application** | `domain`, `shared/kernel` (future), `async-trait`, `thiserror`, `tracing` (for instrumentation only) | `sqlx`, `axum`, `redis`, concrete implementations |
| **infrastructure** | `domain`, `application` (ports only), `sqlx`, `redis`, `reqwest`, `tracing`, `tokio`, `argon2`, `rusty_paseto` | `axum` (except auth middleware types) |
| **interface** | `application` (handlers), `axum`, `serde_json`, `garde`, `validator`, `utoipa` | `sqlx`, `redis`, domain entities directly |

### Enforcement
```bash
# In CI - deny prohibited direct dependencies in domain crate
cargo deny check --deny-direct-dependencies sqlx axum redis reqwest tokio tracing
```

## Consequences

### Positive
- Domain logic is framework-agnostic and testable in isolation
- Easy to swap infrastructure (PostgreSQL → TimescaleDB, Redis → Kafka)
- Clear ownership: each module owns its domain primitives
- Prevents "anemic domain model" where logic lives in services

### Negative
- More boilerplate (traits, mappers, DTOs)
- Requires discipline to not bypass layers
- Initial setup overhead for new modules

## Implementation Notes
- The Identity module (`apps/backend/src/modules/identity`) is the **canonical reference implementation**
- New modules must follow the exact same structure
- `cargo-deny.toml` configuration lives at repo root
- Layer violations fail CI

## Related
- [CONTEXT.md](../CONTEXT.md) — Domain vocabulary
- [ADR-007: No Shared Kernel](./007-no-shared-kernel.md)
- [ADR-009: Manual DI Composition Root](./009-manual-di-composition-root.md)