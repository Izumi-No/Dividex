# Dividex — TDD Workflow Guidelines

> Practical test-driven development workflow with examples from the Identity module. Enforces RED-GREEN-REFACTOR cycle with coverage gates.

---

## TDD Cycle (Mandatory for All Changes)

```
┌─────────────────────────────────────────────────────────────────┐
│ 1. RED   → Write failing test (compile + run + fail)           │
│    - Test must fail for the INTENDED reason                    │
│    - Git commit: `test: add reproducer for <feature/bug>`      │
├─────────────────────────────────────────────────────────────────┤
│ 2. GREEN → Minimal implementation to pass                      │
│    - No gold-plating, no premature abstraction                 │
│    - Git commit: `fix: <feature/bug>`                          │
├─────────────────────────────────────────────────────────────────┤
│ 3. REFACTOR → Clean up, keep tests green                       │
│    - Remove duplication, improve naming, optimize              │
│    - Git commit: `refactor: clean up after <feature/bug>`      │
└─────────────────────────────────────────────────────────────────┘
```

---

## Layer-Specific Testing Strategies

### 1. Domain Layer (100% Coverage Target)

**Strategy**: Pure unit tests, no mocks, property-based where applicable.

```rust
// tests/unit/domain/value_objects_test.rs
use proptest::prelude::*;
use dividex_identity::domain::value_objects::{Email, UserId, PasswordHash, Role};

proptest! {
    #[test]
    fn email_normalizes_and_validates(s in ".*") {
        let result = Email::try_from(s.as_str());
        // Reference implementation of valid email
        let is_valid = !s.trim().is_empty() 
            && regex::Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$").unwrap().is_match(s.trim());
        prop_assert_eq!(result.is_ok(), is_valid);
    }

    #[test]
    fn user_id_is_time_ordered() {
        let id1 = UserId::default();
        std::thread::sleep(std::time::Duration::from_millis(1));
        let id2 = UserId::default();
        prop_assert!(id1.0.timestamp() <= id2.0.timestamp());
    }
}

// Invariant tests (not property-based)
#[test]
fn user_register_emits_user_registered_event() {
    let email = Email::try_from("test@example.com").unwrap();
    let role = Role::Admin;
    let hash = PasswordHash::new("hashed".to_string());
    
    let user = User::register(email.clone(), role, hash.clone());
    let events = user.take_events();
    
    assert_eq!(events.len(), 1);
    match &events[0] {
        DomainEvent::UserRegistered { user_id, email: e, role: r } => {
            assert_eq!(*e, email);
            assert_eq!(*r, role);
            assert!(!user_id.0.is_nil());
        }
        _ => panic!("Expected UserRegistered event"),
    }
}

#[test]
fn user_rehydrate_does_not_emit_events() {
    let user = User::rehydrate(
        UserId::default(),
        Email::try_from("test@example.com").unwrap(),
        Role::Member,
        PasswordHash::new("hash".to_string()),
        OffsetDateTime::now_utc(),
        OffsetDateTime::now_utc(),
    );
    let events = user.take_events();
    assert_eq!(events.len(), 0);  // Critical: rehydrate emits NO events
}
```

**Domain Test Checklist**:
- [ ] Property-based tests for all VO validation/normalization
- [ ] Factory tests: `create_*` emits correct event
- [ ] Factory tests: `reconstruct`/`rehydrate` emits NO events
- [ ] Command tests: each method validates invariants, emits event
- [ ] `take_events()` drains correctly
- [ ] Edge cases: boundary values, invalid inputs, state transitions

---

### 2. Application Layer (95%+ Coverage Target)

**Strategy**: Unit tests with **mocked ports** using `mockall`.

```rust
// tests/unit/application/handlers_test.rs
use mockall::{automock, predicate::*};
use dividex_identity::application::ports::{
    UserRepository, SessionRepository, PasswordHasher, TransactionalEventPublisher
};
use dividex_identity::application::handlers::{AuthHandler, UserHandler};
use dividex_identity::application::commands::{RegisterUser, Login};
use dividex_identity::application::dtos::{RegisterInput, LoginInput, AuthTokens, UserView};
use dividex_identity::domain::value_objects::{Email, UserId, Role, PlainPassword};

// Mock all ports
#[automock]
#[async_trait]
impl UserRepository for MockUserRepository {}

#[automock]
#[async_trait]
impl SessionRepository for MockSessionRepository {}

#[automock]
#[async_trait]
impl PasswordHasher for MockPasswordHasher {}

#[automock]
#[async_trait]
impl TransactionalEventPublisher for MockTransactionalEventPublisher {}

#[tokio::test]
async fn register_creates_user_and_emits_event() {
    // Arrange
    let mut mock_repo = MockUserRepository::new();
    let mut mock_publisher = MockTransactionalEventPublisher::new();
    let mut mock_hasher = MockPasswordHasher::new();
    
    let email = Email::try_from("new@example.com").unwrap();
    let password = PlainPassword::try_from("SecurePass123!").unwrap();
    let hash = PasswordHash::new("hashed_password".to_string());
    
    // Hasher called FIRST (before repo check)
    mock_hasher.expect_hash()
        .with(eq(password.clone()))
        .times(1)
        .returning(|_| Ok(hash.clone()));
    
    // Repo: user doesn't exist
    mock_repo.expect_find_by_email()
        .with(eq(email.clone()))
        .times(1)
        .returning(|_| Ok(None));
    
    // Repo: save user
    mock_repo.expect_save()
        .times(1)
        .returning(|_| Ok(()));
    
    // Publisher: save events (transactional)
    mock_publisher.expect_save_events()
        .times(1)
        .returning(|_| Ok(()));
    
    let handler = UserHandler::new(
        Arc::new(mock_repo),
        Arc::new(mock_publisher),
        Arc::new(mock_hasher),
    );
    
    // Act
    let input = RegisterInput {
        email: "new@example.com".to_string(),
        password: "SecurePass123!".to_string(),
        role: Some("member".to_string()),
    };
    let result = handler.register(input).await;
    
    // Assert
    assert!(result.is_ok());
    let user_view = result.unwrap();
    assert_eq!(user_view.email, "new@example.com");
    assert_eq!(user_view.role, "member");
}

#[tokio::test]
async fn login_emits_session_issued_and_returns_tokens() {
    let mut mock_user_repo = MockUserRepository::new();
    let mut mock_session_repo = MockSessionRepository::new();
    let mut mock_publisher = MockTransactionalEventPublisher::new();
    let mut mock_hasher = MockPasswordHasher::new();
    
    let user_id = UserId::default();
    let email = Email::try_from("test@example.com").unwrap();
    let password = PlainPassword::try_from("SecurePass123!").unwrap();
    let hash = PasswordHash::new("hashed".to_string());
    let session_id = SessionId::default();
    
    // Setup user
    let user = User::rehydrate(user_id, email.clone(), Role::Member, hash.clone(), 
        OffsetDateTime::now_utc(), OffsetDateTime::now_utc());
    
    mock_user_repo.expect_find_by_email()
        .with(eq(email.clone()))
        .returning(move |_| Ok(Some(user.clone())));
    
    mock_hasher.expect_verify()
        .with(eq(password.clone()), eq(hash.clone()))
        .returning(|_, _| Ok(true));
    
    mock_session_repo.expect_save()
        .returning(|_| Ok(()));
    
    mock_publisher.expect_save_events()
        .returning(|_| Ok(()));
    
    // PASETO keys for token generation
    let paseto_keys = vec![PasetoKey::new("test_key".to_string())];
    
    let handler = AuthHandler::new(
        Arc::new(mock_user_repo),
        Arc::new(mock_session_repo),
        Arc::new(mock_publisher),
        Arc::new(mock_hasher),
        900,  // access_ttl
        604800, // refresh_ttl
        Arc::new(paseto_keys),
    );
    
    let input = LoginInput {
        email: "test@example.com".to_string(),
        password: "SecurePass123!".to_string(),
    };
    
    let result = handler.login(input).await;
    
    assert!(result.is_ok());
    let tokens = result.unwrap();
    assert!(!tokens.access_token.is_empty());
    assert!(!tokens.refresh_token.is_empty());
    assert_eq!(tokens.token_type, "Bearer");
}
```

**Critical Mock Expectations** (from Identity module):
| Handler Method | Mock Must Expect |
|----------------|------------------|
| `UserHandler::register` | `hasher.hash()` BEFORE `repo.find_by_email()` |
| `AuthHandler::login` | `hasher.verify(plain, hash)` |
| `AuthHandler::refresh_token` | `repo.find_session_by_id()` with SELECT FOR UPDATE |
| `AuthHandler::logout` | `repo.find_session_by_id()` THEN `repo.save()` |
| `UserHandler::change_password` | `hasher.hash()` THEN `repo.save()` |

**Application Test Checklist**:
- [ ] Each handler method has success path test
- [ ] Each error variant has test (NotFound, InvalidCredentials, etc.)
- [ ] Mock expectations match **exact call order** and **parameters**
- [ ] Test `take_events()` integration (publisher receives events)
- [ ] Test command validation (`try_from_input`)

---

### 3. Infrastructure Layer (80% Coverage Target)

**Strategy**: Integration tests with **real dependencies** via testcontainers.

```rust
// tests/integration/identity_flow_test.rs
use testcontainers::{runners::AsyncRunner, ContainerAsync, GenericImage};
use sqlx::PgPool;
use redis::aio::ConnectionManager;
use dividex_identity::infrastructure::{
    SqlxUserRepository, SqlxSessionRepository, 
    Argon2PasswordHasher, ValkeyEventPublisher,
    OpenBaoClient, TypedUnitOfWork, UnitOfWorkFactory,
};
use dividex_identity::application::handlers::{AuthHandler, UserHandler};

async fn setup_test_infra() -> (PgPool, ConnectionManager, ContainerAsync, ContainerAsync) {
    // PostgreSQL
    let pg = testcontainers::images::postgres::Postgres::default()
        .with_tag("16")
        .start()
        .await
        .unwrap();
    let pg_pool = PgPool::connect(&pg.connection_string()).await.unwrap();
    sqlx::migrate!("./migrations").run(&pg_pool).await.unwrap();
    
    // Valkey
    let valkey = GenericImage::new("valkey/valkey", "9.2-alpine")
        .with_exposed_port(6379)
        .start()
        .await
        .unwrap();
    let valkey_url = format!("redis://{}:{}/", valkey.get_host().await.unwrap(), valkey.get_host_port_ipv4(6379).await.unwrap());
    let valkey_conn = ConnectionManager::new(redis::Client::open(valkey_url).unwrap()).await.unwrap();
    
    (pg_pool, valkey_conn, pg, valkey)
}

#[tokio::test]
async fn full_identity_flow_register_login_refresh_logout() {
    let (pg_pool, valkey_conn, _pg, _valkey) = setup_test_infra().await;
    
    // Real implementations
    let user_repo = Arc::new(SqlxUserRepository::new(pg_pool.clone()));
    let session_repo = Arc::new(SqlxSessionRepository::new(pg_pool.clone()));
    let hasher = Arc::new(Argon2PasswordHasher::new());
    let publisher = Arc::new(ValkeyEventPublisher::new(valkey_conn, "identity:events".to_string(), 3, Duration::from_millis(100), "identity:events:dlq".to_string()));
    let uow_factory = UnitOfWorkFactory::new(pg_pool.clone());
    
    // PASETO keys (test key)
    let paseto_keys = Arc::new(vec![PasetoKey::new("test_key_base64_encoded_32_bytes==".to_string())]);
    
    let auth_handler = Arc::new(AuthHandler::new(
        user_repo.clone(),
        session_repo.clone(),
        Arc::new(TransactionalEventPublisher::new(pg_pool.clone())),
        hasher.clone(),
        900,
        604800,
        paseto_keys.clone(),
    ));
    
    let user_handler = Arc::new(UserHandler::new(user_repo, Arc::new(TransactionalEventPublisher::new(pg_pool.clone())), hasher));
    
    // 1. Register
    let register_input = RegisterInput {
        email: "integration@test.com".to_string(),
        password: "SecurePass123!".to_string(),
        role: Some("member".to_string()),
    };
    let user_view = user_handler.register(register_input).await.unwrap();
    assert_eq!(user_view.email, "integration@test.com");
    
    // 2. Login
    let login_input = LoginInput {
        email: "integration@test.com".to_string(),
        password: "SecurePass123!".to_string(),
    };
    let tokens = auth_handler.login(login_input).await.unwrap();
    assert!(!tokens.access_token.is_empty());
    assert!(!tokens.refresh_token.is_empty());
    
    // 3. Get current user (validates access token)
    let current_user = auth_handler.get_current_user(tokens.access_token.clone()).await.unwrap();
    assert_eq!(current_user.id, user_view.id);
    
    // 4. Refresh token (rotation)
    let new_tokens = auth_handler.refresh_token(tokens.refresh_token.clone()).await.unwrap();
    assert_ne!(new_tokens.access_token, tokens.access_token);
    assert_ne!(new_tokens.refresh_token, tokens.refresh_token);
    
    // 5. Old refresh token should be invalid
    let result = auth_handler.refresh_token(tokens.refresh_token).await;
    assert!(matches!(result, Err(ApplicationError::SessionRevoked | ApplicationError::SessionNotFound)));
    
    // 6. Logout
    auth_handler.logout(new_tokens.refresh_token).await.unwrap();
    
    // 7. Refresh after logout fails
    let result = auth_handler.refresh_token(new_tokens.refresh_token).await;
    assert!(matches!(result, Err(ApplicationError::SessionRevoked | ApplicationError::SessionNotFound)));
}

#[tokio::test]
async fn concurrent_refresh_rotation_prevents_token_reuse() {
    let (pg_pool, valkey_conn, _pg, _valkey) = setup_test_infra().await;
    
    // ... setup handlers ...
    
    // Login once
    let tokens = auth_handler.login(login_input).await.unwrap();
    
    // Spawn 10 concurrent refresh attempts with SAME refresh token
    let handles: Vec<_> = (0..10).map(|_| {
        let handler = auth_handler.clone();
        let refresh_token = tokens.refresh_token.clone();
        tokio::spawn(async move {
            handler.refresh_token(refresh_token).await
        })
    }).collect();
    
    // Collect results
    let results: Vec<_> = futures::future::join_all(handles).await;
    
    // Exactly ONE should succeed, rest should fail with SessionRevoked/NotFound
    let successes = results.iter().filter(|r| r.as_ref().is_ok()).count();
    let failures = results.iter().filter(|r| r.as_ref().is_err()).count();
    
    assert_eq!(successes, 1, "Only one concurrent refresh should succeed");
    assert_eq!(failures, 9, "Nine should fail due to row lock");
}
```

**Integration Test Checklist**:
- [ ] testcontainers for PostgreSQL, Valkey, OpenBao
- [ ] Real SQLx repositories (no mocks)
- [ ] Real ValkeyEventPublisher (tests retry/DLQ)
- [ ] Full flow tests (register → login → refresh → logout)
- [ ] Concurrency tests (SELECT FOR UPDATE validation)
- [ ] Migration tests (sqlx::migrate)

---

### 4. Contract Tests (100% Endpoint Coverage)

**Strategy**: OpenAPI schema validation using `utoipa` + `axum-test`.

```rust
// tests/contract/openapi_test.rs
use axum_test::TestServer;
use utoipa::OpenApi;
use dividex_identity::infrastructure::api::{ApiDoc, routes};

#[tokio::test]
async fn openapi_spec_is_valid() {
    let app = routes();  // Build router with all endpoints
    let server = TestServer::new(app).unwrap();
    
    // Generate OpenAPI spec
    let spec = ApiDoc::openapi();
    let json = serde_json::to_string_pretty(&spec).unwrap();
    
    // Validate required fields
    assert!(spec.info.title.contains("Dividex"));
    assert!(spec.info.version == "1.0.0");
    assert!(!spec.paths.paths.is_empty());
    
    // Check all identity endpoints documented
    let paths: Vec<_> = spec.paths.paths.keys().cloned().collect();
    assert!(paths.contains(&"/auth/register".to_string()));
    assert!(paths.contains(&"/auth/login".to_string()));
    assert!(paths.contains(&"/auth/refresh".to_string()));
    assert!(paths.contains(&"/auth/logout".to_string()));
    assert!(paths.contains(&"/auth/me".to_string()));
    assert!(paths.contains(&"/users".to_string()));
}

#[tokio::test]
async fn register_endpoint_matches_schema() {
    let app = routes();
    let server = TestServer::new(app).unwrap();
    
    let response = server.post("/auth/register")
        .json(&serde_json::json!({
            "email": "contract@test.com",
            "password": "SecurePass123!",
            "role": "member"
        }))
        .await;
    
    assert_eq!(response.status_code(), 201);
    
    // Validate response matches UserView schema
    let user_view: UserView = response.json();
    assert!(user_view.id.len() > 0);
    assert_eq!(user_view.email, "contract@test.com");
    assert_eq!(user_view.role, "member");
    assert!(user_view.created_at.len() > 0);
}

#[tokio::test]
async fn login_endpoint_rejects_invalid_credentials() {
    let app = routes();
    let server = TestServer::new(app).unwrap();
    
    let response = server.post("/auth/login")
        .json(&serde_json::json!({
            "email": "nonexistent@test.com",
            "password": "wrong"
        }))
        .await;
    
    assert_eq!(response.status_code(), 401);
    let error: ApiError = response.json();
    assert_eq!(error.error, "InvalidCredentials");
}
```

**Contract Test Checklist**:
- [ ] OpenAPI spec generates without errors
- [ ] All endpoints have request/response schemas
- [ ] Validation errors (garde) return 400 with details
- [ ] Auth errors return 401/403 with correct codes
- [ ] Not found returns 404

---

## Coverage Enforcement

### CI Pipeline (`.github/workflows/ci.yml`)

```yaml
jobs:
  unit:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Run unit tests
        run: cargo test -p backend --lib --no-default-features
      - name: Check coverage
        run: |
          cargo install cargo-tarpaulin
          cargo tarpaulin --out Xml -- --lib --no-default-features
          # Fail if coverage < 80%
          bash <(curl -s https://codecov.io/bash) -f coverage.xml -t ${{ secrets.CODECOV_TOKEN }}
  
  integration:
    runs-on: ubuntu-latest
    services:
      postgres:
        image: postgres:16
        env: { POSTGRES_USER: postgres, POSTGRES_PASSWORD: postgres, POSTGRES_DB: postgres }
        ports: [5432:5432]
        options: --health-cmd="pg_isready" --health-interval=10s --health-timeout=5s --health-retries=5
      valkey:
        image: valkey/valkey:9.2-alpine
        ports: [6379:6379]
      openbao:
        image: openbao/openbao:latest
        env: { BAO_DEV_ROOT_TOKEN_ID: root, BAO_DEV_LISTEN_ADDRESS: 0.0.0.0:8200 }
        ports: [8200:8200]
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Run integration tests
        run: cargo test -p backend --test mod --features config
  
  contract:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Run contract tests
        run: cargo test -p backend --test mod --features api-docs
  
  load:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Run k6 baseline test
        run: |
          docker run --rm -i grafana/k6 run - < tests/load/baseline.js
```

### Local Coverage Check
```bash
# Install tarpaulin
cargo install cargo-tarpaulin

# Run with coverage
cargo tarpaulin --out Html -- --lib --no-default-features

# Open report
open tarpaulin-report.html
```

---

## Test Data Builders (Pattern)

```rust
// tests/support/builders.rs
pub struct UserBuilder {
    email: Email,
    role: Role,
    password_hash: PasswordHash,
}

impl UserBuilder {
    pub fn new() -> Self {
        Self {
            email: Email::try_from("test@example.com").unwrap(),
            role: Role::Member,
            password_hash: PasswordHash::new("hash".to_string()),
        }
    }
    
    pub fn email(mut self, email: Email) -> Self { self.email = email; self }
    pub fn role(mut self, role: Role) -> Self { self.role = role; self }
    pub fn password_hash(mut self, hash: PasswordHash) -> Self { self.password_hash = hash; self }
    
    pub fn build(self) -> User {
        User::rehydrate(
            UserId::default(),
            self.email,
            self.role,
            self.password_hash,
            OffsetDateTime::now_utc(),
            OffsetDateTime::now_utc(),
        )
    }
    
    pub fn build_new(self) -> User {
        User::register(self.email, self.role, self.password_hash)
    }
}

// Usage
let user = UserBuilder::new()
    .email(Email::try_from("admin@test.com").unwrap())
    .role(Role::Admin)
    .build_new();
```

---

## Anti-Patterns to Avoid

| ❌ Don't | ✅ Do |
|----------|-------|
| Test implementation details | Test user-visible behavior |
| Share test data between tests | Each test creates own data |
| Mock domain logic | Test domain directly, mock ports |
| Skip error path tests | Test every ApplicationError variant |
| Use `time::sleep` in tests | Use `tokio::time::pause()` for time control |
| Test private methods | Test via public API |
| Write tests after code | RED first, always |

---

## Quick Reference: Test Commands

```bash
# Unit tests only (fast, no docker)
cargo test -p backend --lib --no-default-features

# All tests (requires docker)
cargo test -p backend --lib --test mod --features config

# Contract tests (OpenAPI)
cargo test -p backend --test mod --features api-docs

# Specific test with output
cargo test -p backend --lib --no-default-features -- concurrent_refresh -- --nocapture

# Coverage report
cargo tarpaulin --out Html -- --lib --no-default-features

# Watch mode (requires cargo-watch)
cargo watch -x "test -p backend --lib --no-default-features"
```

---

*These guidelines ensure consistent, high-quality tests across all Dividex modules. Follow the Identity module patterns exactly.*