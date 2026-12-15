# Dividex Backend — Agent Instructions

This document captures the architectural patterns and conventions established in the **Identity module** (`apps/backend/src/modules/identity`) for the Dividex backend. All new modules should follow these patterns.

---

## Project Overview

**Dividex** is a modular monolith backend built with Rust, implementing Clean Architecture with domain-driven design. The Identity module is the canonical implementation serving as the reference for all future modules.

### Key Technologies

| Category | Technology |
|----------|------------|
| Language | Rust 2024 Edition |
| Web Framework | Axum 0.8 |
| Database | PostgreSQL (sqlx 0.9) |
| Event Bus | Valkey/Redis Streams |
| Secret Management | OpenBao (Vault KV v2) |
| Auth Tokens | PASETO v4.local (rusty_paseto) |
| Password Hashing | Argon2 (argon2 crate) |
| Validation | Garde (input DTOs) |
| API Docs | utoipa (OpenAPI 3.1) |
| Observability | OpenTelemetry, Prometheus, Jaeger |
| Testing | testcontainers, mockall, proptest, axum-test |
| Config | config crate (YAML, feature-gated) |

---

## Module Structure (Clean Architecture)

```
modules/identity/
├── domain/                          # 🟢 PURE - Zero external deps
│   ├── entities/                    # Aggregates: User, RefreshSession
│   ├── value_objects/               # Email, UserId, SessionId, PasswordHash, PlainPassword, RefreshTokenHash, Role
│   ├── events.rs                    # DomainEvent enum (user.registered, session.issued, etc.)
│   └── errors.rs                    # IdentityError + sub-errors (EmailError, PasswordError, ...)
├── application/                     # 🟡 USE CASES - Orchestration only
│   ├── commands/                    # RegisterUser, Login, RefreshToken, ChangePassword, DemoteUser, RemoveUser, RevokeSession
│   ├── dtos/                        # Input/Output DTOs (RegisterInput, LoginInput, AuthTokens, UserView)
│   ├── ports/                       # Traits: UserRepository, SessionRepository, PasswordHasher, EventPublisher, VaultClient
│   ├── handlers/                    # AuthHandler, UserHandler (stateless, inject ports)
│   └── errors.rs                    # ApplicationError (wraps domain + port errors)
└── infrastructure/                  # 🔵 ADAPTERS - Implementations
    ├── persistence/                 # SqlxUserRepository, SqlxSessionRepository (PostgreSQL)
    ├── security/                    # Argon2PasswordHasher
    ├── messaging/                   # ValkeyEventPublisher (Redis Streams + dead letter)
    ├── vault/                       # OpenBaoClient (PASETO key management)
    └── api/                         # Axum routes, middleware, validation (garde), error mapping
```

**Enforced Rule**: `domain` imports only `std`, `serde`, `uuid`, `time`, `thiserror`, `regex`. No `sqlx`, `axum`, `redis`, `tokio`, `tracing`.

---

## Core Patterns

### 1. Value Objects (Validated, Immutable, Encapsulated)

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

### 2. Aggregates (Event-Sourcing Lite)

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

### 3. Domain Events (Enum-based, Module-Scoped)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum DomainEvent {
    UserRegistered { user_id: UserId, email: Email, role: Role },
    UserPasswordChanged { user_id: UserId },
    UserDemoted { user_id: UserId, old_role: Role },
    SessionIssued { session_id: SessionId, user_id: UserId },
    SessionRevoked { session_id: SessionId, user_id: UserId },
    SessionRefreshed { old_session_id: SessionId, new_session_id: SessionId, user_id: UserId },
}

impl DomainEvent {
    pub fn event_type(&self) -> &'static str { ... }      // "user.registered"
    pub fn aggregate_type(&self) -> &'static str { ... }  // "user" | "session"
    pub fn aggregate_id(&self) -> UserId { ... }
}
```

### 4. Ports (Traits in Application Layer)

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

### 5. Commands + Queries (CQRS-lite)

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

// Queries = methods on handlers (no separate query objects)
pub struct UserHandler<R, P, H> { ... }
impl<R, P, H> UserHandler<R, P, H> {
    pub async fn get_user(&self, user_id: UserId) -> Result<UserView, ApplicationError> { ... }
    pub async fn count_active_admins(&self) -> Result<usize, ApplicationError> { ... }
}
```

### 6. Unit of Work (Atomic Transactions + Outbox)

```rust
// infrastructure/persistence/unit_of_work.rs
pub struct TypedUnitOfWork {
    tx: UnsafeCell<Option<Transaction<'static, sqlx::Postgres>>>,
}

impl TypedUnitOfWork {
    // User operations
    pub async fn save_user(&mut self, user: &User) -> Result<(), UserRepositoryError> { ... }
    pub async fn find_user_by_id(&mut self, id: &UserId) -> Result<Option<User>, UserRepositoryError> { ... }
    pub async fn find_user_by_email(&mut self, email: &Email) -> Result<Option<User>, UserRepositoryError> { ... }
    
    // Session operations
    pub async fn save_session(&mut self, session: &RefreshSession) -> Result<(), UserRepositoryError> { ... }
    pub async fn find_session_by_id(&mut self, id: &SessionId) -> Result<Option<RefreshSession>, UserRepositoryError> { ... }
    
    // Transaction control
    pub fn transaction(&mut self) -> Option<&mut Transaction<'static, sqlx::Postgres>> { ... }
    pub async fn commit(self) -> Result<(), sqlx::Error> { ... }
    pub async fn rollback(self) -> Result<(), sqlx::Error> { ... }
}
```

**Key Feature**: Uses `SELECT FOR UPDATE` on `find_session_by_id` to prevent race conditions during concurrent token refresh.

### 7. Event Publishing (Outbox Pattern via Valkey Streams)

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

### 8. Error Handling (Layered, thiserror)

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

### 9. Dependency Injection (Composition Root in main.rs)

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

### 10. PASETO Token Management

```rust
// PASETO v4.local symmetric encryption
// Keys: 32-byte symmetric key, stored base64 in Vault at secret/data/identity/paseto-keys
// Rotation: rotate_paseto_keys() fetches new key, keeps old for verification window

// Token claims:
{
    "iss": "dividex",
    "sub": "<user_id>",
    "aud": "dividex-api",
    "jti": "<session_id>",
    "exp": "...", "iat": "...", "nbf": "...",  // RFC3339
    "type": "access" | "refresh"
}

// Refresh token stored as SHA-256 hash in DB (RefreshTokenHash)
```

---

## Testing Strategy

| Layer | Strategy | Tools |
|-------|----------|-------|
| **Domain** | Property-based (invariants) | `proptest` |
| **Application** | Unit tests with mocked ports | `mockall` + `axum-test` |
| **Infrastructure** | Integration tests (testcontainers) | `testcontainers` (PostgreSQL, Valkey) |
| **Contract** | OpenAPI spec validation | `utoipa` + `axum-test` |

**Example Domain Test**:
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

**Example Application Test**:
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

## Feature Flags (Cargo.toml)

```toml
[features]
default = ["observability", "api-docs"]
observability = [...]  # OpenTelemetry, Prometheus, tracing
api-docs = [...]       # utoipa, swagger-ui
config = [...]         # config crate (YAML)
full = ["observability", "api-docs", "config"]
```

**Pattern**: All non-core deps are feature-gated. `main.rs` uses `#[cfg(feature = "...")]` for optional setup.

---

## Observability (When Enabled)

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

## Configuration (YAML + Environment)

```yaml
# config/default.yaml
server:
  host: "0.0.0.0"
  port: 3000

database:
  url: "postgres://postgres:postgres@127.0.0.1:5432/postgres"
  max_connections: 10

valkey:
  url: "redis://:valkey@127.0.0.1:6379"
  stream_name: "identity:events"
  max_retries: 3
  base_backoff_ms: 100

vault:
  address: "http://127.0.0.1:8200"
  token: "root"
  mount_path: "secret"
  secret_path: "identity/paseto-keys"

observability:
  otlp_endpoint: "http://localhost:4317"
  trace_sample_rate: 0.1
  metrics_port: 9090
  log_level: "info"

auth:
  access_token_ttl_secs: 900      # 15 min
  refresh_token_ttl_secs: 604800  # 7 days
```

---

## CI/CD Pipeline

```yaml
# .github/workflows/ci.yml
jobs:
  unit:
    runs-on: ubuntu-latest
    steps: [cargo test --lib]
  
  integration:
    runs-on: ubuntu-latest
    services: [postgres, valkey, openbao]
    steps: [cargo test --test mod]
  
  contract:
    runs-on: ubuntu-latest
    steps: [cargo test --test mod --features api-docs]
  
  build:
    runs-on: ubuntu-latest
    steps: [cargo build --features full]
  
  load:
    runs-on: ubuntu-latest
    steps: [k6 run tests/load/baseline.js]
  
  audit:
    runs-on: ubuntu-latest
    steps: [cargo audit, cargo deny check]
```

---

## Load Testing (k6 Scripts)

| Script | Purpose |
|--------|---------|
| `baseline.js` | Normal load (RPS ramp) |
| `spike.js` | Sudden traffic spikes |
| `soak.js` | Long-running stability |
| `token_rotation.js` | Concurrent refresh race condition validation |

---

## Docker Compose (Development)

```yaml
# docker-compose.yml
services:
  postgres:
    image: postgres:16
    environment:
      POSTGRES_USER: postgres
      POSTGRES_PASSWORD: postgres
      POSTGRES_DB: postgres
    ports: ["5432:5432"]
  
  valkey:
    image: valkey/valkey:9.2-alpine
    ports: ["6379:6379"]
  
  openbao:
    image: openbao/openbao:latest
    environment:
      BAO_DEV_ROOT_TOKEN_ID: root
      BAO_DEV_LISTEN_ADDRESS: 0.0.0.0:8200
    ports: ["8200:8200"]
  
  jaeger:
    image: jaegertracing/all-in-one:1.57
    ports: ["16686:16686", "4317:4317"]
  
  prometheus:
    image: prom/prometheus:v2.52
    ports: ["9090:9090"]
```

---

## Quick Reference: Identity Module as Canonical Example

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

## Running Tests

```bash
# All tests (unit + integration + contract)
cargo test -p backend --lib --test mod

# Unit tests only (fast)
cargo test -p backend --lib

# Integration tests (requires docker)
cargo test -p backend --test mod

# Contract tests (OpenAPI)
cargo test -p backend --test mod --features api-docs

# With observability features
cargo test -p backend --features full
```

---

## Key Decisions & Rationale

| Decision | Rationale |
|----------|-----------|
| **No Shared Kernel** | Avoids premature abstraction; each module owns its domain primitives |
| **No Full CQRS** | Single handler per aggregate for reads + writes; commands are explicit, queries are methods |
| **PASETO v4.local** | Modern, secure token format; symmetric keys simpler than JWKS |
| **OpenBao/Vault** | Centralized secret management; key rotation without redeploy |
| **Valkey Streams** | Better performance than PostgreSQL outbox; native retry/DLQ |
| **UnitOfWork with SELECT FOR UPDATE** | Prevents lost updates on concurrent refresh without application-level locks |
| **Outbox Pattern** | Guarantees at-least-once event delivery; no dual-write problem |
| **Feature-gated deps** | Faster CI for minimal builds; optional observability/docs |
| **Manual DI in main.rs** | Explicit, no framework magic; easy to understand and debug |
| **Enum-based Domain Events** | Simpler than trait objects; exhaustive matching, serde-friendly |

---

## Anti-Patterns to Avoid

| ❌ Don't | ✅ Do |
|----------|-------|
| Import `sqlx`, `axum`, `redis` in `domain` | Keep domain pure |
| Put business logic in handlers | Handlers only orchestrate |
| Mutate aggregates after `rehydrate` | Use command methods |
| Emit events from `rehydrate` | Events only from factories/commands |
| Share domain types across modules | Each module owns its VOs |
| Skip `take_events()` after save | Always drain events post-persist |
| Hardcode config values | Use config crate + env vars |
| Use `Mutex` for async code | Use `tokio::sync::Mutex` or channels |
| Return domain entities from API | Map to output DTOs |

---

## Next Module Checklist

When adding a new bounded context (e.g., `household`, `billing`, `iot`):

1. [ ] Create module structure per canonical layout
2. [ ] Define Value Objects (copy email.rs pattern)
3. [ ] Define Aggregates (copy user.rs pattern: factory + rehydrate + commands + take_events)
4. [ ] Define Domain Events (enum per module)
5. [ ] Define Domain Errors
6. [ ] Define Repository Ports (application/ports)
7. [ ] Implement Repositories (infrastructure/persistence)
8. [ ] Define Commands (with try_from_input)
9. [ ] Implement Handlers (generic over ports)
10. [ ] Add UnitOfWork methods for new entities
11. [ ] Add Event Publisher integration
12. [ ] Write domain tests (proptest)
13. [ ] Write handler tests (mockall)
14. [ ] Write integration tests (testcontainers)
15. [ ] Add API routes with garde validation
16. [ ] Add OpenAPI schemas (utoipa)
17. [ ] Wire in main.rs composition root
18. [ ] Add k6 load test script
19. [ ] Update CI to run new module tests

---

## Useful Commands

```bash
# Check compilation
cargo check -p backend --features full

# Run tests with output
cargo test -p backend --lib --test mod -- --nocapture

# Generate OpenAPI spec
cargo run -p backend --features api-docs -- --export-openapi

# Run load test (requires running services)
k6 run tests/load/baseline.js -e BASE_URL=http://localhost:3000

# Database migrations
sqlx migrate run --database-url postgres://postgres:postgres@127.0.0.1:5432/postgres

# Initialize OpenBao secrets
./scripts/init-secrets.sh
```

---

*This document reflects the patterns established in the Identity module as of the current implementation. Update when patterns evolve.*