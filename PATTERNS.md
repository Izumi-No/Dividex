# Dividex — Architectural Patterns Report

> **Generated from analysis of `apps/backend/src/modules/identity` (implemented) + `docs/` (target architecture)**

---

## 1. Patterns Already Implemented (Identity Module)

### 1.1 Module Structure (Clean Architecture Layers)

```
modules/identity/
├── domain/                    # 🟢 PURE - Zero external deps
│   ├── entities/              # Aggregates: User, RefreshSession
│   ├── value_objects/         # Email, UserId, SessionId, PasswordHash, PlainPassword, RefreshTokenHash, Role
│   ├── events.rs              # DomainEvent enum (user.registered, session.issued, etc.)
│   └── errors.rs              # IdentityError + sub-errors (EmailError, PasswordError, ...)
├── application/               # 🟡 USE CASES - Orchestration only
│   ├── commands/              # RegisterUser, Login, RefreshToken, ChangePassword, DemoteUser, RemoveUser, RevokeSession
│   ├── dtos/                  # Input/Output DTOs (RegisterInput, LoginInput, AuthTokens, UserView)
│   ├── ports/                 # Traits: UserRepository, SessionRepository, PasswordHasher, EventPublisher, VaultClient
│   ├── handlers/              # AuthHandler, UserHandler (stateless, inject ports)
│   └── errors.rs              # ApplicationError (wraps domain + port errors)
└── infrastructure/            # 🔵 ADAPTERS - Implementations
    ├── persistence/           # SqlxUserRepository, SqlxSessionRepository (PostgreSQL)
    ├── security/              # Argon2PasswordHasher
    ├── messaging/             # ValkeyEventPublisher (Redis Streams + dead letter)
    ├── vault/                 # OpenBaoClient (PASETO key management)
    └── api/                   # Axum routes, middleware, validation (garde), error mapping
```

**Key rule enforced**: `domain` imports only `std`, `serde`, `uuid`, `time`, `thiserror`, `regex`. No `sqlx`, `axum`, `redis`, `tokio`, `tracing`.

### 1.2 Value Objects (Validated, Immutable, Encapsulated)

```rust
// Pattern: newtype wrapper + TryFrom + validation in private fn
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Email(String);

impl TryFrom<String> for Email {
    type Error = EmailError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        let normalized = value.trim().to_ascii_lowercase();
        Self::validate(&normalized)?;  // private validation
        Ok(Self(normalized))
    }
}

// Sensitive types redact Debug
impl fmt::Debug for PlainPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PlainPassword([REDACTED])")
    }
}

// ID types use Uuid::now_v7() (time-ordered) as default
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UserId(Uuid);
impl Default for UserId { fn default() -> Self { Self(Uuid::now_v7()) } }
```

**Conventions**:
- `TryFrom<String>` + `TryFrom<&str>` + `FromStr`
- `AsRef<str>` + `Borrow<str>` for ergonomic usage
- `Display` for logging
- Private `validate()` method
- `Default` = `Uuid::now_v7()` for IDs
- `Debug` redacts secrets

### 1.3 Aggregates (Event-Sourcing Lite)

```rust
#[derive(Debug, Clone)]
pub struct User {
    id: UserId,
    email: Email,
    role: Role,
    password_hash: PasswordHash,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    pending_events: Vec<DomainEvent>,  // NOT persisted
}

impl User {
    // Factory: creates new aggregate + emits event
    pub fn register(email: Email, role: Role, password_hash: PasswordHash) -> Self { ... }
    
    // Factory: reconstructs from DB (NO events emitted)
    pub fn rehydrate(id, email, role, password_hash, created_at, updated_at) -> Self { ... }
    
    // Command: mutates state + emits event
    pub fn change_password(&mut self, new_hash: PasswordHash) { ... }
    pub fn demote_to_member(&mut self, active_admins: usize) -> Result<(), IdentityError> { ... }
    
    // Event drain (called by handler after persist)
    pub fn take_events(&mut self) -> Vec<DomainEvent> { std::mem::take(&mut self.pending_events) }
}
```

**Rules**:
- `register()` / `issue()` = factories for new aggregates (emit events)
- `rehydrate()` = factory for existing data (NO events)
- Business logic in methods (invariants checked)
- `take_events()` drains events after successful persistence

### 1.4 Domain Events (Enum-based, Module-Scoped)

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
    pub fn event_type(&self) -> &'static str { ... }      // "user.registered"
    pub fn aggregate_type(&self) -> &'static str { ... }  // "user" | "session"
    pub fn aggregate_id(&self) -> UserId { ... }
}
```

**Note**: Current impl uses **enum per module** (not trait-based). Documentation targets trait-based `DomainEvent` in shared kernel.

### 1.5 Ports (Traits in Application Layer)

```rust
// application/ports/user_repository.rs
#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn save(&self, user: &User) -> Result<(), UserRepositoryError>;
    async fn find_by_id(&self, id: &UserId) -> Result<Option<User>, UserRepositoryError>;
    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, UserRepositoryError>;
    async fn find_all(&self) -> Result<Vec<User>, UserRepositoryError>;
    async fn delete(&self, id: &UserId) -> Result<(), UserRepositoryError>;
    async fn count_active_admins(&self) -> Result<usize, UserRepositoryError>;
}

// Blanket impl for Arc<T> (enables shared ownership in DI)
#[async_trait]
impl<T: UserRepository + ?Sized> UserRepository for Arc<T> { ... }
```

**Pattern**: Each port has:
- Trait in `application/ports/`
- Custom error enum (wraps `sqlx::Error` etc.)
- `#[async_trait]` + `Send + Sync`
- Blanket `Arc<T>` impl for DI ergonomics

### 1.6 CQRS (Commands + Queries in Handlers)

```rust
// Commands = pure data + validation (try_from_input)
#[derive(Debug, Clone)]
pub struct RegisterUser {
    pub email: Email,
    pub password_hash: PasswordHash,
    pub role: Role,
}

impl RegisterUser {
    pub async fn try_from_input(input: RegisterInput, hasher: &impl PasswordHasher) -> Result<Self, ApplicationError> { ... }
}

// Queries = methods on handlers (no separate query objects yet)
pub struct UserHandler<R, P, H> { ... }
impl<R, P, H> UserHandler<R, P, H> {
    pub async fn get_user(&self, user_id: UserId) -> Result<UserView, ApplicationError> { ... }
    pub async fn count_active_admins(&self) -> Result<usize, ApplicationError> { ... }
}
```

**Current state**: Commands are explicit structs; queries are handler methods. Documentation targets separate `Query` trait + query objects.

### 1.7 Event Publishing (Outbox Pattern via Valkey Streams)

```rust
// infrastructure/messaging/valkey_publisher.rs
pub struct ValkeyEventPublisher {
    conn: Arc<Mutex<ConnectionManager>>,
    stream_key: String,
    max_retries: u32,
    base_backoff: Duration,
    dead_letter_key: String,
}

#[async_trait]
impl EventPublisher for ValkeyEventPublisher {
    async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError> {
        for event in events {
            self.publish_with_retry(&event).await?;  // retry + exponential backoff
        }
        Ok(())
    }
}
```

**Features**:
- Redis Streams (`XADD`) with `event_type`, `aggregate_type`, `aggregate_id`, `payload`
- Retry with exponential backoff (configurable)
- Dead letter queue on persistent failure
- Structured logging (tracing)

### 1.8 Error Handling (Layered, thiserror)

```
Domain Errors (domain/errors.rs)
    IdentityError, EmailError, PasswordError, UserIdError, SessionIdError, RefreshSessionError
        ↓ From impls
Application Errors (application/errors.rs)
    ApplicationError::UserAlreadyExists | InvalidCredentials | UserNotFound | SessionNotFound | SessionExpired | LastAdmin | InvalidToken
    ApplicationError::Repository(UserRepositoryError) | PasswordHash | EventPublish | Domain(IdentityError) | Validation(String)
        ↓ IntoResponse in routes
HTTP Errors (infrastructure/api/routes.rs)
    AppError::BadRequest | Unauthorized | Forbidden | NotFound | Internal | Application(ApplicationError)
```

**Rule**: Domain errors are pure; Application errors wrap port errors + domain errors; HTTP layer maps to status codes.

### 1.9 Dependency Injection (Composition Root in main.rs)

```rust
// main.rs - manual wiring (no DI framework)
let user_repo = Arc::new(SqlxUserRepository::new(pg_pool.clone()));
let session_repo = Arc::new(SqlxSessionRepository::new(pg_pool.clone()));
let publisher = Arc::new(event_publisher);
let hasher = Arc::new(Argon2PasswordHasher::new());

let auth_handler = Arc::new(AuthHandler::new(
    user_repo.clone(),
    session_repo.clone(),
    publisher.clone(),
    hasher.clone(),
    access_token_ttl,
    refresh_token_ttl,
    paseto_keys.clone(),
));

let user_handler = Arc::new(UserHandler::new(user_repo, publisher, hasher));

let app = Router::new()
    .nest("/auth", auth_routes(auth_handler.clone(), user_handler.clone(), Arc::new(paseto_keys.clone())))
    .nest("/users", user_routes(user_handler.clone(), Arc::new(paseto_keys)));
```

**Pattern**: `main.rs` = composition root. All deps created here, handed to handlers, then to routes.

### 1.10 Testing Strategy

| Layer | Strategy | Tools |
|-------|----------|-------|
| **Domain** | Property-based (invariants) | `proptest` |
| **Application** | Unit tests with mocked ports | `mockall` + `axum-test` |
| **Infrastructure** | Integration tests (testcontainers) | `testcontainers` (PostgreSQL, Redis) |
| **Contract** | OpenAPI schema validation | `utoipa` + `axum-test` |

**Example domain test**:
```rust
proptest! {
    #[test]
    fn email_normalizes_and_validates(s in ".*") {
        let result = Email::try_from(s.as_str());
        // validate against RFC-like rules
        prop_assert_eq!(result.is_ok(), is_valid);
    }
}
```

**Example application test**:
```rust
#[automock]
#[async_trait]
impl UserRepository for MockUserRepository { ... }

#[tokio::test]
async fn register_creates_user_and_emits_event() {
    mock_hasher.expect_hash().returning(|_| Ok(hash));
    mock_repo.expect_find_by_email().returning(|_| Ok(None));
    mock_repo.expect_save().returning(|_| Ok(()));
    mock_publisher.expect_publish().returning(|_| Ok(()));
    // ... assert
}
```

---

## 2. Gaps: Current Code vs. Documented Architecture

| Area | Documented Target | Current (Identity) | Gap |
|------|-------------------|---------------------|-----|
| **Shared Kernel** | `shared/kernel/` with Value Objects, Events, CQRS, Errors, Ports | **None** — each module duplicates basics | ❌ Missing entirely |
| **UnitOfWork** | `shared/kernel/ports/unit_of_work.rs` trait + `PostgresUnitOfWork` | **None** — repos save directly, no transaction boundary | ❌ Missing |
| **Cross-Module Ports** | `billing` → `household` via `MembershipPort` trait | **None** — identity is standalone | ❌ Missing |
| **Domain Services** | `SplitCalculator`, `UsageAnalyzer` in `domain/services/` | **None** — logic in handlers/aggregates | ❌ Missing |
| **Queries (CQRS)** | Explicit `Query` trait + query objects in `application/queries/` | Handler methods (`get_user`, `count_active_admins`) | ⚠️ Partial |
| **Domain Events** | Trait `DomainEvent` in shared kernel + `EventHandler` trait | Enum `DomainEvent` per module | ⚠️ Different approach |
| **DI Container** | `di/container.rs` with `Container` struct | `main.rs` manual wiring | ⚠️ Works but not reusable |
| **Stub Modules** | `household`, `billing`, `iot`, `authorization`, `notifications` | Empty `mod.rs` only | ❌ Not implemented |
| **TimescaleDB** | Separate pool + repositories for telemetry | Single `PgPool` | ❌ Missing |
| **API Versioning** | `/api/v1/` prefix, versioned routes | No versioning | ⚠️ Missing |
| **AuthZ Module** | Separate `authorization` module with policies | Role checks in handlers | ⚠️ Coupled |

---

## 3. Base Patterns to Enforce (Derived from Best Practices + Current Code)

### 3.1 Module Template (Every Bounded Context)

```
modules/{context}/
├── domain/
│   ├── aggregates/           # Aggregate roots (factory + rehydrate + commands + take_events)
│   ├── entities/             # Non-root entities (BillItem, BillSplit, IoTReading)
│   ├── value_objects/        # Validated newtypes (Money, Weight, Period, Email, ...)
│   ├── repositories/         # Repository TRAITS (ports) — NOT impls
│   ├── services/             # Domain services (stateless, pure logic)
│   ├── events/               # DomainEvent enum (or trait impls)
│   └── errors.rs             # DomainError + sub-errors
├── application/
│   ├── commands/             # Command structs + try_from_input(ports)
│   ├── queries/              # Query structs + Query trait impl
│   ├── ports/                # Traits: RepositoryPort, ServicePort, EventPublisher, etc.
│   ├── handlers/             # CommandHandler, QueryHandler (inject ports)
│   ├── dtos/                 # Input/Output DTOs (garde validation)
│   └── errors.rs             # ApplicationError (wraps domain + port errors)
├── infrastructure/
│   ├── persistence/          # SQLx repos, mappers, migrations
│   ├── external/             # OCR, MQTT, Email, Vault clients
│   ├── auth/                 # JWT, PASETO, password hasher impls
│   ├── messaging/            # EventPublisher impl (Kafka/Redis)
│   └── api/                  # Axum routes + middleware + error mapping
└── mod.rs                    # Re-exports
```

### 3.2 Layer Dependency Rules (Enforce via `cargo-deny`)

| Layer | CAN Import | CANNOT Import |
|-------|------------|---------------|
| **domain** | `std`, `serde`, `uuid`, `time`, `chrono`, `rust_decimal`, `thiserror`, `regex`, `async-trait` | `sqlx`, `axum`, `redis`, `reqwest`, `tokio`, `tracing`, `mockall` |
| **application** | `domain`, `shared/kernel`, `async-trait`, `thiserror` | `sqlx`, `axum`, `redis`, concrete impls |
| **infrastructure** | `domain`, `application` (ports), `sqlx`, `redis`, `reqwest`, `tracing`, `tokio` | `axum` (except auth middleware) |
| **interface (api)** | `application` (handlers), `axum`, `serde_json`, `garde`, `validator` | `sqlx`, `redis`, domain entities directly |

**CI Check**:
```bash
cargo deny check --deny-direct-dependencies sqlx axum redis reqwest tokio tracing
```

### 3.3 Value Object Checklist

- [ ] `#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]`
- [ ] Private inner field (`struct Email(String)`)
- [ ] `TryFrom<String>` + `TryFrom<&str>` + `FromStr`
- [ ] Private `validate(&str) -> Result<(), VOError>`
- [ ] `AsRef<str>` + `Borrow<str>` + `Display`
- [ ] `Default` for IDs (`Uuid::now_v7()`)
- [ ] `Debug` redacts secrets (`[REDACTED]`)
- [ ] Unit tests (property-based with `proptest`)

### 3.4 Aggregate Checklist

- [ ] `#[derive(Debug, Clone)]` (no `Copy`)
- [ ] Private fields + public getters (`fn id(&self) -> UserId`)
- [ ] Factory: `fn create(...) -> Result<Self, DomainError>` — emits event
- [ ] Factory: `fn rehydrate(...) -> Self` — **no events**
- [ ] Command methods: `fn do_something(&mut self, ...) -> Result<(), DomainError>` — mutates + emits
- [ ] `pending_events: Vec<DomainEvent>` (or `Vec<Box<dyn DomainEvent>>`)
- [ ] `fn take_events(&mut self) -> Vec<DomainEvent>` drains events
- [ ] Invariants enforced in commands (not in getters)
- [ ] Unit tests for each command + invariant

### 3.5 Repository Port Checklist

- [ ] Trait in `application/ports/{entity}_repository.rs`
- [ ] `#[async_trait]`, `Send + Sync`
- [ ] Methods: `save`, `find_by_id`, `find_by_*`, `delete`, `count_*`
- [ ] Custom error enum wrapping `sqlx::Error`
- [ ] Blanket `impl<T: Repo + ?Sized> Repo for Arc<T>`
- [ ] Impl in `infrastructure/persistence/{Db}{Entity}Repository`
- [ ] Mapper: `row_to_entity(&PgRow) -> Result<Entity, RepoError>`
- [ ] Integration tests with testcontainers

### 3.6 Event Publishing Checklist

- [ ] Port: `EventPublisher` trait in `application/ports/`
- [ ] `async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError>`
- [ ] Impl: `ValkeyEventPublisher` / `KafkaEventPublisher` in `infrastructure/messaging/`
- [ ] Retry + exponential backoff
- [ ] Dead letter queue on persistent failure
- [ ] Structured logging (event_type, aggregate_id, retries)
- [ ] Serialization via `serde_json`

### 3.7 Handler Checklist

- [ ] Generic over ports: `struct Handler<R, P, H> where R: Repo, P: Publisher, H: Hasher`
- [ ] `pub fn new(repo: R, publisher: P, hasher: H) -> Self`
- [ ] Command methods: `async fn handle_cmd(&self, cmd: Command) -> Result<Output, AppError>`
- [ ] Query methods: `async fn handle_query(&self, query: Query) -> Result<Output, AppError>`
- [ ] **No business logic** — only orchestration:
    1. Validate input (DTO → Command)
    2. Load aggregate(s) via repo
    3. Call aggregate command(s)
    4. Save via repo
    5. Publish events
    6. Return output DTO
- [ ] Unit tests with `mockall` mocking all ports

### 3.8 Cross-Module Communication

**Synchronous (Port)**:
```rust
// billing/application/ports/membership_port.rs
#[async_trait]
pub trait MembershipPort: Send + Sync {
    async fn get_member_weight(&self, household_id: Uuid, user_id: Uuid) -> Result<SplitWeight, ApplicationError>;
    async fn list_members(&self, household_id: Uuid) -> Result<Vec<MemberInfo>, ApplicationError>;
    async fn is_admin(&self, household_id: Uuid, user_id: Uuid) -> Result<bool, ApplicationError>;
}

// household/infrastructure/persistence/membership_port_impl.rs
pub struct MembershipPortImpl { membership_repo: MembershipRepository }
#[async_trait]
impl MembershipPort for MembershipPortImpl { ... }
```

**Asynchronous (Domain Events)**:
```rust
// household/domain/events/member_weight_changed.rs
#[derive(Debug, Clone, Serialize)]
pub struct MemberWeightChanged { ... }

// billing/application/handlers/household_event_handler.rs
pub struct HouseholdEventHandler { billing_service: BillingService }
#[async_trait]
impl EventHandler<MemberWeightChanged> for HouseholdEventHandler {
    async fn handle(&self, event: MemberWeightChanged) -> Result<(), ApplicationError> {
        self.billing_service.recalculate_draft_splits(event.household_id).await
    }
}
```

**Rule**: **Never** import another module's `domain` directly.

### 3.9 DI Container Pattern (Target)

```rust
// di/container.rs
pub struct Container {
    // Identity
    pub authenticate_use_case: AuthenticateUseCase,
    pub register_user_use_case: RegisterUserUseCase,
    // Household
    pub create_household_use_case: CreateHouseholdUseCase,
    pub membership_port: MembershipPortImpl,
    // Billing
    pub create_bill_use_case: CreateBillUseCase,
    // Shared
    pub event_publisher: KafkaEventPublisher,
    pub unit_of_work: PostgresUnitOfWork,
}

impl Container {
    pub fn build(config: &Config) -> Self {
        // 1. Connections (pg, timescale, redis, kafka)
        // 2. Repositories
        // 3. Infrastructure services (cache, token_store, ocr, jwt, hasher)
        // 4. Event publisher
        // 5. Unit of Work
        // 6. Use Cases (injecting repos, ports, uow, publisher)
        // 7. Cross-module ports (membership_port injected into billing)
        Container { ... }
    }
}
```

### 3.10 UnitOfWork Pattern (Target)

```rust
// shared/kernel/ports/unit_of_work.rs
#[async_trait]
pub trait UnitOfWork: Send + Sync {
    async fn begin(&self) -> Result<Transaction, ApplicationError>;
    async fn commit(&self, tx: Transaction) -> Result<(), ApplicationError>;
    async fn rollback(&self, tx: Transaction) -> Result<(), ApplicationError>;
}

// Usage in use case:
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

---

## 4. Recommended Next Steps (Priority Order)

| Priority | Task | Effort |
|----------|------|--------|
| **P0** | Create `shared/kernel/` with Value Objects (Money, Weight, Period, Uuid, Timestamp), DomainEvent trait, EventPublisher trait, CQRS base (Command/Query/Handler), DomainError/ApplicationError base, UnitOfWork trait | 1-2 weeks |
| **P0** | Implement `UnitOfWork` (Postgres) + integrate in identity handlers | 3-5 days |
| **P1** | Implement `household` module (aggregates: Household, Membership; ports; repos; handlers; routes) | 2-3 weeks |
| **P1** | Implement `billing` module + `MembershipPort` integration with household | 3-4 weeks |
| **P1** | Implement `authorization` module (policies, permissions) | 1-2 weeks |
| **P2** | Implement `iot` module (TimescaleDB repos, continuous aggregates) | 3-4 weeks |
| **P2** | Extract `di/container.rs` — move wiring from `main.rs` | 1 week |
| **P2** | Add `cargo-deny` config for layer enforcement in CI | 2 days |
| **P3** | API versioning (`/api/v1/`) + OpenAPI spec generation | 1 week |
| **P3** | Contract tests for inter-module ports | 1 week |

---

## 5. Quick Reference: Identity Module as Canonical Example

When implementing new modules, **copy the identity patterns**:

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

## 6. Configuration & Feature Flags

```toml
# Cargo.toml features
[features]
default = ["observability", "api-docs"]
observability = [...]  # OpenTelemetry, Prometheus, tracing
api-docs = [...]       # utoipa, swagger-ui
config = [...]         # config crate (YAML)
full = ["observability", "api-docs", "config"]
```

**Pattern**: All non-core deps are feature-gated. `main.rs` uses `#[cfg(feature = "...")]` for optional setup.

---

## 7. Observability Patterns (When Enabled)

```rust
// observability/metrics.rs
pub fn record_http_request(method: &str, path: &str, status: u16, duration: Duration) { ... }
pub fn record_auth_operation(operation: &str, success: bool, duration: Duration) { ... }
pub fn record_db_query(query: &str, success: bool, duration: Duration) { ... }
pub fn record_valkey_event(success: bool, retries: u32, duration: Duration) { ... }

// Middleware (observability/middleware.rs)
pub fn metrics_middleware(req, next) { ... }
pub fn trace_layer() -> TowerLayer { ... }

// Health (observability/health.rs)
pub fn health_routes(pg_pool, publisher, vault) -> Router { ... }
```

---

*Generated by analyzing `/home/izumi/Dividex/apps/backend/src/modules/identity` and `/home/izumi/Dividex/docs/*.md`*