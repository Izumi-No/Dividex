# ADR-006: Enum-based Domain Events per Module

## Status
Accepted

## Date
2026-12-13

## Context
We need a domain event representation that supports:
- Serialization for event publishing (Valkey Streams)
- Exhaustive matching in handlers
- Module-scoped events (no shared kernel)
- Easy debugging/logging

Options:
- **Trait objects** (`Box<dyn DomainEvent>`) — dynamic dispatch, hard to serialize, not exhaustive
- **Enum per module** — static dispatch, exhaustive matching, serde-friendly, module-owned
- **Shared kernel enum** — couples modules, violates bounded context isolation

## Decision
**Enum per module** (`DomainEvent` enum in each module's `domain/events.rs`).

### Identity Module Example
```rust
// modules/identity/domain/events.rs
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum DomainEvent {
    UserRegistered { user_id: UserId, email: Email, role: Role },
    UserPasswordChanged { user_id: UserId },
    UserDemoted { user_id: UserId, old_role: Role },
    UserRemoved { user_id: UserId },
    SessionIssued { session_id: SessionId, user_id: UserId },
    SessionRevoked { session_id: SessionId, user_id: UserId },
    SessionRefreshed { old_session_id: SessionId, new_session_id: SessionId, user_id: UserId },
}

impl DomainEvent {
    pub fn event_type(&self) -> &'static str { ... }
    pub fn aggregate_type(&self) -> &'static str { ... }
    pub fn aggregate_id(&self) -> UserId { ... }
}
```

### Serialization for Valkey
```rust
// Automatic via serde_json
let payload = serde_json::to_string(&event)?;
valkey.xadd(&stream_key, "*", &[
    ("event_type", event.event_type()),
    ("aggregate_type", event.aggregate_type()),
    ("aggregate_id", event.aggregate_id().to_string()),
    ("payload", &payload),
    ("occurred_at", Utc::now().to_rfc3339()),
]).await?;
```

## Consequences

### Positive
- **Exhaustive matching**: Compiler ensures all variants handled
- **Zero-cost**: No dynamic dispatch, monomorphized
- **Serializable**: `serde` derives work out of the box
- **Module-owned**: Each bounded context defines its own events
- **Debuggable**: `#[derive(Debug)]` gives full structural output
- **Versionable**: `#[non_exhaustive]` allows adding variants without breaking consumers

### Negative
- **No cross-module event handling via trait**: Consumers must match on concrete enum (or use stringly-typed `event_type`)
- **Duplication**: Common fields (occurred_at, aggregate_id) repeated per module
- **Consumer coupling**: Downstream modules must know upstream enum (mitigated: stringly-typed consumer)

## Mitigations
- **Stringly-typed consumers**: Event handlers in other modules use `event_type` string for routing, deserialize payload as `serde_json::Value`
- **Future shared kernel**: If cross-module event handling becomes critical, introduce `shared/kernel/events/DomainEvent` trait with `event_type()` only

## Related
- [ADR-007: No Shared Kernel](./007-no-shared-kernel.md)
- [ADR-004: Valkey Event Publishing](./004-valkey-event-publishing.md)
- `apps/backend/src/modules/identity/domain/events.rs`
- Target: `docs/clean-architecture.md` shows trait-based approach for future modules