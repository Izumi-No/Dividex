# Dividex — Compliance Report: Codebase vs. Documented Architecture

> **Scope**: Validation of `apps/backend` against `docs/modular-monolith.md`, `docs/clean-architecture.md`, `docs/entities.md`
> **Date**: 2026-12-11
> **Reference Implementation**: Identity module (only fully implemented module)

---

## Executive Summary

| Metric | Status |
|--------|--------|
| **Modules with full domain/application/infrastructure** | 1/6 (Identity only) |
| **Shared Kernel (`shared/kernel/`)** | ❌ Missing entirely |
| **UnitOfWork / Transaction Boundary** | ❌ Missing — repos save directly |
| **Cross-Module Ports (e.g., `MembershipPort`)** | ❌ Not applicable yet (stubs empty) |
| **Domain Events (trait-based, shared kernel)** | ⚠️ Enum-based per module only |
| **DI Container (`di/container.rs`)** | ❌ Manual wiring in `main.rs` only |
| **TimescaleDB / Telemetry Pool** | ❌ Single `PgPool` only |
| **Authorization Module** | ❌ Missing (role checks in handlers) |
| **Layer Dependency Enforcement (cargo-deny)** | ❌ Not configured |

**Overall Conformity**: ~25% — Identity module is a **strong canonical implementation** of the target patterns, but the architectural foundation (shared kernel, DI container, UnitOfWork) and 5/6 bounded contexts are missing.

---

## 1. AS-IS Validation: What Conforms (Identity Module)

The **Identity module** serves as the reference implementation and **largely conforms** to the documented patterns:

### ✅ Module Structure (Clean Architecture Layers)
```
modules/identity/
├── domain/                    # 🟢 PURE - Zero external deps
│   ├── entities/              # User, RefreshSession (aggregate roots)
│   ├── value_objects/         # Email, UserId, SessionId, PasswordHash, PlainPassword, RefreshTokenHash, Role
│   ├── events.rs              # DomainEvent enum (user.registered, session.issued, etc.)
│   └── errors.rs              # IdentityError + sub-errors
├── application/               # 🟡 USE CASES - Orchestration only
│   ├── commands/              # RegisterUser, Login, RefreshToken, ChangePassword, DemoteUser, RemoveUser, RevokeSession
│   ├── dtos/                  # Input/Output DTOs with `garde` validation
│   ├── ports/                 # Traits: UserRepository, SessionRepository, PasswordHasher, EventPublisher, VaultClient
│   ├── handlers/              # AuthHandler, UserHandler (stateless, inject ports)
│   └── errors.rs              # ApplicationError (wraps domain + port errors)
└── infrastructure/            # 🔵 ADAPTERS - Implementations
    ├── persistence/           # SqlxUserRepository, SqlxSessionRepository (PostgreSQL)
    ├── security/              # Argon2PasswordHasher
    ├── messaging/             # ValkeyEventPublisher (Redis Streams + dead letter)
    ├── vault/                 # OpenBaoClient (PASETO key management)
    └── api/                   # Axum routes, middleware, validation, error mapping
```

**Key rule enforced**: `domain` imports only `std`, `serde`, `uuid`, `time`, `thiserror`, `regex`. **No** `sqlx`, `axum`, `redis`, `tokio`, `tracing`.

### ✅ Value Objects (Validated, Immutable, Encapsulated)
- Newtype wrappers with `TryFrom<String>` + private `validate()`
- `AsRef<str>`, `Borrow<str>`, `Display` for ergonomic usage
- `Default = Uuid::now_v7()` for IDs (time-ordered)
- `Debug` redacts secrets (`PlainPassword([REDACTED])`)
- Property-based tests with `proptest`

### ✅ Aggregates (Event-Sourcing Lite)
- Factory `register()` emits `DomainEvent::UserRegistered`
- Factory `rehydrate()` **does not emit events**
- Command methods mutate state + emit events (`change_password`, `demote_to_member`)
- `take_events()` drains events after successful persistence
- Invariants enforced in command methods (e.g., `LastAdmin` check)

### ✅ Domain Events (Enum-based, Module-Scoped)
```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum DomainEvent {
    UserRegistered { user_id: UserId, email: Email, role: Role },
    UserPasswordChanged { user_id: UserId },
    UserDemoted { user_id: UserId, old_role: Role },
    // ...
}
impl DomainEvent {
    pub fn event_type(&self) -> &'static str { ... }
    pub fn aggregate_type(&self) -> &'static str { ... }
    pub fn aggregate_id(&self) -> UserId { ... }
}
```
**Note**: Current impl uses **enum per module** (not trait-based). Documentation targets trait-based `DomainEvent` in shared kernel.

### ✅ Ports (Traits in Application Layer)
- Each port: trait in `application/ports/`, custom error enum, `#[async_trait]` + `Send + Sync`
- Blanket `impl<T: Repo + ?Sized> Repo for Arc<T>` for DI ergonomics

### ✅ CQRS (Commands + Queries)
- Commands = pure data + validation via `try_from_input(ports)`
- Queries = handler methods (no separate query objects yet)
- Documentation targets explicit `Query` trait + query objects

### ✅ Event Publishing (Outbox Pattern via Valkey Streams)
- Redis Streams (`XADD`) with `event_type`, `aggregate_type`, `aggregate_id`, `payload`
- Retry with exponential backoff (configurable)
- Dead letter queue on persistent failure
- Structured logging (tracing)

### ✅ Error Handling (Layered, `thiserror`)
```
Domain Errors (domain/errors.rs)
    IdentityError, EmailError, PasswordError, UserIdError, SessionIdError, RefreshSessionError
        ↓ From impls
Application Errors (application/errors.rs)
    ApplicationError::UserAlreadyExists | InvalidCredentials | UserNotFound | SessionNotFound | SessionExpired | LastAdmin | InvalidToken
    ApplicationError::Repository | PasswordHash | EventPublish | Domain(IdentityError) | Validation(String)
        ↓ IntoResponse in routes
HTTP Errors (infrastructure/api/routes.rs)
    AppError::BadRequest | Unauthorized | Forbidden | NotFound | Internal | Application(ApplicationError)
```

### ✅ Dependency Injection (Composition Root in `main.rs`)
Manual wiring — all deps created in `main.rs`, handed to handlers, then to routes. Works but not reusable.

### ✅ Testing Strategy
| Layer | Strategy | Tools |
|-------|----------|-------|
| Domain | Property-based (invariants) | `proptest` |
| Application | Unit tests with mocked ports | `mockall` + `axum-test` |
| Infrastructure | Integration tests (testcontainers) | `testcontainers` (PostgreSQL, Redis) |
| Contract | OpenAPI schema validation | `utoipa` + `axum-test` |

### ✅ Configuration & Feature Flags
All non-core deps feature-gated (`observability`, `api-docs`, `config`). `main.rs` uses `#[cfg(feature = "...")]`.

---

## 2. Gaps: Current Code vs. Documented Architecture

| Area | Documented Target (`docs/`) | Current (Identity) | Gap Severity |
|------|----------------------------|---------------------|--------------|
| **Shared Kernel** | `shared/kernel/` with Value Objects, Events, CQRS, Errors, Ports | **None** — each module duplicates basics | 🔴 **P0** |
| **UnitOfWork** | `shared/kernel/ports/unit_of_work.rs` trait + `PostgresUnitOfWork` | **None** — repos save directly, no transaction boundary | 🔴 **P0** |
| **Cross-Module Ports** | `billing` → `household` via `MembershipPort` trait | **None** — identity is standalone | 🔴 **P1** |
| **Domain Services** | `SplitCalculator`, `UsageAnalyzer` in `domain/services/` | **None** — logic in handlers/aggregates | 🔴 **P1** |
| **Queries (CQRS)** | Explicit `Query` trait + query objects in `application/queries/` | Handler methods (`get_user`, `count_active_admins`) | 🟡 **P1** |
| **Domain Events** | Trait `DomainEvent` in shared kernel + `EventHandler` trait | Enum `DomainEvent` per module | 🟡 **P1** |
| **DI Container** | `di/container.rs` with `Container` struct | `main.rs` manual wiring | 🟡 **P2** |
| **Stub Modules** | `household`, `billing`, `iot`, `authorization`, `notifications` | Empty `mod.rs` only | 🔴 **P1** |
| **TimescaleDB** | Separate pool + repositories for telemetry | Single `PgPool` | 🔴 **P1** |
| **API Versioning** | `/api/v1/` prefix, versioned routes | No versioning | 🟡 **P2** |
| **AuthZ Module** | Separate `authorization` module with policies | Role checks in handlers | 🟡 **P2** |
| **Layer Enforcement** | `cargo-deny` config in CI | Not configured | 🟡 **P2** |

---

## 3. Module-by-Module Status

### 3.1 Identity — **COMPLIANT** (Reference Implementation)
All patterns implemented correctly. See Section 1 for details.

### 3.2 Household — **STUB ONLY**
```
modules/household/
├── domain/mod.rs      # empty
├── application/mod.rs # empty
├── infrastructure/mod.rs # empty
└── mod.rs             # re-exports empty modules
```
**Missing per docs/modular-monolith.md**:
- Aggregates: `Household`, `Membership`
- Value Objects: `HouseholdId`, `HouseholdName`, `MemberRole`, `SplitWeight`
- Repositories: `HouseholdRepository`, `MembershipRepository` (traits)
- Domain Services: `HouseholdDomainService`
- Events: `HouseholdCreated`, `MemberInvited`, `MemberJoined`, `MemberRoleChanged`, `MemberWeightChanged`
- Commands: `CreateHousehold`, `InviteMember`, `AcceptInvitation`, `UpdateMemberRole`, `UpdateMemberWeight`, `RemoveMember`
- Queries: `GetHousehold`, `ListMembers`, `GetMyHousehold`
- Ports: `HouseholdRepositoryPort`, `MembershipRepositoryPort`, `MembershipPort` (for billing/iot)
- Infrastructure: PostgreSQL repos, HTTP routes

### 3.3 Billing — **STUB ONLY**
Same empty structure. **Missing per docs**:
- Aggregates: `Bill`, `BillType`
- Entities: `BillItem`, `BillSplit`
- Value Objects: `BillId`, `BillStatus`, `BillCategory`, `ItemCategory`, `Money`, `Period`, `SplitWeight`
- Repositories: 5 repository traits
- Domain Services: `BillDomainService`, `SplitCalculator`, `OcrParser`
- Events: `BillCreated`, `BillConfirmed`, `BillSettled`, `BillSplitRecalculated`, `BillTypeCreated`
- Commands: 8 commands (create, confirm, settle, OCR, splits, bill_type CRUD)
- Queries: 5 queries (get, list, balances, spending, types)
- Ports: `BillRepositoryPort`, `BillTypeRepositoryPort`, `OcrServicePort`, `MembershipPort` (from household)
- Infrastructure: PostgreSQL repos, Tesseract/API OCR, HTTP routes

### 3.4 IoT — **STUB ONLY**
Same empty structure. **Missing per docs**:
- Aggregates: `Device`
- Entities: `Reading`
- Value Objects: `DeviceId`, `DeviceType`, `DeviceLocation`, `SensorReading`, `SessionId`
- Repositories: `DeviceRepository`, `ReadingRepository` (traits)
- Domain Services: `IoTDomainService`, `UsageAnalyzer`
- Events: `DeviceRegistered`, `DeviceAssigned`, `ReadingsReceived`, `SessionCompleted`
- Commands: 4 commands (register, assign, ingest, complete)
- Queries: 7 queries (device, readings, hourly/daily aggregates, usage by user)
- Ports: `DeviceRepositoryPort`, `ReadingRepositoryPort`, `MembershipPort` (from household)
- Infrastructure: **TimescaleDB** repos (`TimescaleDeviceRepository`, `TimescaleReadingRepository`, `TimescaleAggregateRepository`), MQTT subscriber, HTTP routes

### 3.5 Authorization — **MISSING ENTIRELY**
Not even a stub. **Required per docs**:
- Aggregate: `PermissionSet`
- Value Objects: `Permission`, `Resource`, `Action`
- Domain Service: `PolicyEvaluator`
- Events: `PermissionGranted`
- Commands: `GrantPermission`, `RevokePermission`
- Queries: `CheckPermission`
- Middleware: `AuthorizationMiddleware`
- Purpose: Extract role/policy checks from handlers

### 3.6 Notifications — **MISSING ENTIRELY**
Future module per docs.

---

## 4. Cross-Cutting Concerns

### 4.1 Shared Kernel (CRITICAL MISSING)
**Documented** (`docs/modular-monolith.md`, `docs/clean-architecture.md`):
```rust
shared/kernel/
├── value_objects/
│   ├── uuid.rs         // pub type Uuid = uuid::Uuid
│   ├── timestamp.rs    // pub type Timestamp = DateTime<Utc>
│   ├── money.rs        // Money { cents: i64 }
│   └── weight.rs       // Weight { basis_points: u32 }
├── events/
│   ├── domain_event.rs // trait DomainEvent
│   └── event_publisher.rs // trait EventPublisher
├── cqrs/
│   ├── command.rs      // trait Command
│   ├── query.rs        // trait Query
│   └── handler.rs      // trait Handler
├── errors/
│   ├── domain_error.rs // enum DomainError
│   └── application_error.rs // enum ApplicationError
└── ports/
    ├── unit_of_work.rs // trait UnitOfWork
    ├── cache_port.rs
    ├── queue_port.rs
    └── clock.rs
```
**Current**: Each module redefines `UserId`, `SessionId`, `Email`, etc. No shared `Money`, `Weight`, `Period`. No `UnitOfWork` trait.

### 4.2 UnitOfWork / Transaction Boundary (CRITICAL MISSING)
**Documented pattern**:
```rust
async fn execute(&self, cmd: CreateBillCommand) -> Result<Bill, ApplicationError> {
    let mut tx = self.uow.begin().await?;
    self.bill_repo.save(&bill).await?;
    self.bill_item_repo.save_batch(&items).await?;
    self.bill_split_repo.save_batch(&splits).await?;
    self.uow.commit(tx).await?;
    
    for event in bill.take_events() {
        self.event_publisher.publish(event).await?;
    }
    Ok(bill)
}
```
**Current**: Each repository method opens its own transaction (or uses `ON CONFLICT`). No atomic multi-repo operations possible.

### 4.3 Cross-Module Communication (NOT TESTABLE YET)
**Documented**:
- **Synchronous**: `billing` imports `household::application::ports::MembershipPort` trait; `household` implements it in `infrastructure`
- **Asynchronous**: `household` emits `MemberWeightChanged`; `billing` handles via `EventHandler<MemberWeightChanged>`
- **Rule**: **Never** import another module's `domain` directly

**Current**: Not applicable — stubs empty.

### 4.4 DI Container (MANUAL ONLY)
**Documented**: `di/container.rs` with `Container::build(config)` wiring all connections, repos, use cases, cross-module ports.
**Current**: `main.rs` manual wiring for identity only. Not reusable, not testable as a unit.

### 4.5 Database Architecture
| Database | Documented | Current |
|----------|------------|---------|
| Primary (PostgreSQL) | `dividex` — households, users, bills, splits | ✅ Users + refresh_sessions only |
| Telemetry (TimescaleDB) | `dividex_telemetry` — iot_readings hypertable, continuous aggregates | ❌ Missing |
| Redis/Valkey | Cache, sessions, rate limiter, queues, event streams | ✅ Event streams only |
| OpenBao/Vault | PASETO key management | ✅ Implemented |

### 4.6 Entity Model Alignment (docs/entities.md)
| Entity | Documented Schema | Current Migration |
|--------|-------------------|-------------------|
| `households` | id, name, settings(JSONB), created_at | ❌ Missing |
| `users` | id, household_id, name, email, password_hash, role, weight_default, avatar_url, created_at | ⚠️ Partial (no household_id, weight_default, avatar_url) |
| `bill_types` | id, household_id, name, category, config(JSONB), created_at | ❌ Missing |
| `bills` | id, household_id, bill_type_id, period_start/end, total_amount, status, notes, created_by, created_at, confirmed_at, settled_at | ❌ Missing |
| `bill_items` | id, bill_id, description, quantity, unit_price, total_price, category, metadata(JSONB), created_at | ❌ Missing |
| `bill_splits` | id, bill_id, user_id, weight, amount_calculated, is_custom, UNIQUE(bill_id,user_id) | ❌ Missing |
| `iot_devices` | id, household_id, type, location, user_id, config(JSONB), created_at | ❌ Missing |
| `iot_readings` | hypertable(device_id, ts, flow_ml, duration_sec, temp_c, presence, session_id, metadata) | ❌ Missing |
| Continuous Aggregates | `iot_readings_1h`, `iot_readings_1d` with policies | ❌ Missing |

---

## 5. Layer Dependency Rule Violations (Potential)

Since stubs are empty, no violations yet. **Identity module passes** — domain has zero forbidden imports.

**Required CI check** (from docs):
```bash
cargo deny check --deny-direct-dependencies sqlx axum redis reqwest tokio tracing
```

---

## 6. Recommendations (Priority Order)

### P0 — Foundation (Do First)
1. **Create `shared/kernel/`** with:
   - Value Objects: `Uuid`, `Timestamp`, `Money`, `Weight`, `Period`, `Percentage`, `Email`, `Document`
   - Events: `DomainEvent` trait, `EventPublisher` trait
   - CQRS: `Command`, `Query`, `Handler` traits
   - Errors: `DomainError`, `ApplicationError` base enums
   - Ports: `UnitOfWork`, `CachePort`, `QueuePort`, `Clock`
2. **Implement `PostgresUnitOfWork`** + integrate in identity handlers (wrap multi-repo ops)
3. **Add `cargo-deny` config** to CI for layer enforcement

### P1 — Core Bounded Contexts
4. **Implement `household` module** (aggregates, ports, repos, handlers, routes, `MembershipPort` impl)
5. **Implement `billing` module** + `MembershipPort` integration with household
6. **Implement `authorization` module** (extract policy checks from handlers)
7. **Add TimescaleDB pool** + `iot` module (repos, continuous aggregates, MQTT)

### P2 — Architecture Hardening
8. **Extract `di/container.rs`** — move wiring from `main.rs`, make it testable
9. **Add API versioning** (`/api/v1/`) + OpenAPI spec generation
10. **Contract tests** for inter-module ports (`MembershipPort`)

### P3 — Observability & DX
11. **Standardize observability** across all modules (metrics, tracing, health)
12. **Document migration path** for future microservice extraction (keep ports stable)

---

## 7. Identity Module as Canonical Template

When implementing new modules, **copy these patterns exactly**:

| Pattern | Identity File | Copy To |
|---------|---------------|---------|
| Value Object | `domain/value_objects/email.rs` | `modules/{x}/domain/value_objects/` |
| Aggregate | `domain/entities/user.rs` | `modules/{x}/domain/aggregates/` |
| Entity | `domain/entities/refresh_session.rs` | `modules/{x}/domain/entities/` |
| Domain Event | `domain/events.rs` | `modules/{x}/domain/events/` |
| Domain Error | `domain/errors.rs` | `modules/{x}/domain/errors.rs` |
| Repository Port | `application/ports/user_repository.rs` | `modules/{x}/application/ports/` |
| Repository Impl | `infrastructure/persistence/repositories.rs` | `modules/{x}/infrastructure/persistence/` |
| Command | `application/commands/register_user.rs` | `modules/{x}/application/commands/` |
| Handler | `application/handlers/user_handler.rs` | `modules/{x}/application/handlers/` |
| Event Publisher | `infrastructure/messaging/valkey_publisher.rs` | `modules/{x}/infrastructure/messaging/` |
| Routes | `infrastructure/api/routes.rs` | `modules/{x}/infrastructure/api/` |
| Domain Tests | `tests/unit/domain/value_objects_test.rs` | `tests/unit/domain/` |
| Handler Tests | `tests/unit/application/handlers_test.rs` | `tests/unit/application/` |

---

## 8. Validation Checklist for Future Modules

Before marking a module "done", verify:

### Domain Layer
- [ ] Zero forbidden imports (`sqlx`, `axum`, `redis`, `tokio`, `tracing`)
- [ ] All value objects: `TryFrom`, private `validate()`, `Debug` redacts secrets
- [ ] Aggregates: `create()` emits events, `rehydrate()` does not, `take_events()` drains
- [ ] Domain events: `event_type()`, `aggregate_id()`, `aggregate_type()`
- [ ] Domain errors: pure, no external deps
- [ ] Repository traits (ports) in `domain/repositories/` — **NOT impls**

### Application Layer
- [ ] Commands: `try_from_input(ports)` for validation
- [ ] Queries: explicit query objects + `Query` trait (target)
- [ ] Ports: traits with custom errors, `Arc<T>` blanket impl
- [ ] Handlers: generic over ports, **no business logic**, orchestration only
- [ ] Application errors wrap domain + port errors

### Infrastructure Layer
- [ ] Repos implement application ports, use `sqlx`, mappers (`row_to_entity`)
- [ ] Event publisher: retry + backoff + dead letter + structured logging
- [ ] Routes: `garde` validation, error mapping to HTTP status codes
- [ ] Integration tests with testcontainers

### Cross-Module
- [ ] Never import another module's `domain`
- [ ] Sync: use ports (traits) defined in *consumer's* `application/ports/`
- [ ] Async: emit domain events, consume via `EventHandler` trait

---

## 9. Conclusion

The **Identity module is an excellent reference implementation** that correctly demonstrates:
- Clean Architecture layer separation
- Value Object / Aggregate / Domain Event patterns
- Ports/Adapters with proper DI
- CQRS command structure
- Outbox pattern event publishing
- Layered error handling
- Property-based domain testing

**However**, the **architectural foundation is incomplete**:
1. **No shared kernel** — every module will duplicate `Money`, `Weight`, `Period`, `UnitOfWork`, `DomainEvent` trait
2. **No UnitOfWork** — no atomic multi-repository transactions
3. **No DI container** — manual wiring doesn't scale
4. **5/6 bounded contexts are empty stubs**
5. **TimescaleDB not configured** — IoT telemetry cannot work
6. **No layer enforcement in CI** — drift will happen

**Recommendation**: Invest 1-2 weeks in **P0 foundation** (shared kernel, UnitOfWork, cargo-deny) before implementing remaining modules. The identity module patterns are solid — replicate them once the foundation exists.

---

*Report generated by analyzing `/home/izumi/Dividex/apps/backend/src` against `/home/izumi/Dividex/docs/*.md`*