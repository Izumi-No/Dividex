# ADR-010: TDD Workflow with 80% Coverage

## Status
Accepted

## Date
2026-12-13

## Context
We need a consistent, enforced testing methodology across all modules. The Identity module achieved:
- 100% domain coverage (property-based)
- 95%+ application coverage (mocked ports)
- Integration tests with testcontainers
- Contract tests for OpenAPI

But this was ad-hoc. We need a codified workflow for future modules.

## Decision
**Test-Driven Development (TDD) with mandatory RED-GREEN-REFACTOR cycle** and **minimum 80% coverage** per layer.

### TDD Cycle (Per Feature/Bug)
```
1. RED   → Write failing test (compile + run)
2. GREEN → Minimal implementation to pass
3. REFACTOR → Clean up, keep tests green
```

### Git Checkpoint Commits (Required)
| Stage | Commit Message Format | Evidence |
|-------|----------------------|----------|
| RED | `test: add reproducer for <feature/bug>` | Test compiles, runs, fails for intended reason |
| GREEN | `fix: <feature/bug>` | Same test target passes |
| REFACTOR | `refactor: clean up after <feature/bug>` | Tests remain green |

### Coverage Targets by Layer

| Layer | Target | Strategy | Tools |
|-------|--------|----------|-------|
| **Domain** | 100% | Property-based (invariants), exhaustive enum matching | `proptest`, `cargo tarpaulin` |
| **Application** | 95% | Unit tests with mocked ports (mockall) | `mockall`, `axum-test` |
| **Infrastructure** | 80% | Integration tests with real DB/Valkey (testcontainers) | `testcontainers`, `sqlx` |
| **Contract** | 100% endpoints | OpenAPI schema validation | `utoipa`, `axum-test` |

### Test Organization
```
tests/
├── unit/
│   ├── domain/
│   │   ├── value_objects_test.rs    # proptest
│   │   ├── aggregates_test.rs       # invariant tests
│   │   └── events_test.rs
│   └── application/
│       ├── handlers_test.rs         # mockall
│       └── commands_test.rs
├── integration/
│   ├── identity_flow_test.rs        # testcontainers (PG, Valkey)
│   └── persistence_test.rs
└── contract/
    └── openapi_test.rs              # schema validation
```

### Domain Testing Patterns
```rust
// Property-based (proptest)
proptest! {
    #[test]
    fn email_normalizes_and_validates(s in ".*") {
        let result = Email::try_from(s.as_str());
        prop_assert_eq!(result.is_ok(), is_valid_email(&s));
    }

    #[test]
    fn user_id_is_time_ordered() {
        let id1 = UserId::default();
        std::thread::sleep(Duration::from_millis(1));
        let id2 = UserId::default();
        prop_assert!(id1.0.timestamp() <= id2.0.timestamp());
    }
}

// Invariant tests
#[test]
fn user_register_emits_event() {
    let user = User::register(email, role, hash);
    let events = user.take_events();
    assert_eq!(events.len(), 1);
    assert_matches!(events[0], DomainEvent::UserRegistered { ... });
}
```

### Application Testing Patterns
```rust
// mockall setup
#[automock]
#[async_trait]
impl UserRepository for MockUserRepository { ... }

#[tokio::test]
async fn register_creates_user_and_emits_event() {
    // Arrange
    let mut mock_repo = MockUserRepository::new();
    mock_repo.expect_find_by_email()
        .returning(|_| Ok(None));
    mock_repo.expect_save()
        .returning(|_| Ok(()));

    let mut mock_publisher = MockEventPublisher::new();
    mock_publisher.expect_publish()
        .returning(|_| Ok(()));

    let mut mock_hasher = MockPasswordHasher::new();
    mock_hasher.expect_hash()
        .returning(|_| Ok(password_hash));

    let handler = UserHandler::new(Arc::new(mock_repo), Arc::new(mock_publisher), Arc::new(mock_hasher));

    // Act
    let result = handler.register(register_input).await;

    // Assert
    assert!(result.is_ok());
    // Verify mocks called
}
```

### Integration Testing Patterns
```rust
// testcontainers setup
#[tokio::test]
async fn full_identity_flow() {
    let pg = Postgres::default().start().await?;
    let valkey = GenericContainer::new("valkey/valkey:9.2-alpine").start().await?;
    
    let pool = PgPool::connect(&pg.connection_string()).await?;
    sqlx::migrate!().run(&pool).await?;
    
    let conn = ConnectionManager::new(redis::Client::open(valkey.connection_string())?).await?;
    
    // Build real handlers with real infrastructure
    let handler = build_test_handler(pool, conn).await;
    
    // Test real flows
    let tokens = handler.login(login_input).await?;
    let user = handler.get_user(tokens.access_token).await?;
    // ...
}
```

### CI Enforcement
```yaml
# .github/workflows/ci.yml
jobs:
  unit:
    steps:
      - cargo test -p backend --lib --no-default-features
      - cargo tarpaulin --out Xml -- --lib
      - bash <(curl -s https://codecov.io/bash)  # enforce 80%+
  
  integration:
    services: [postgres, valkey, openbao]
    steps:
      - cargo test -p backend --test mod --features config
  
  contract:
    steps:
      - cargo test -p backend --test mod --features api-docs
```

## Consequences

### Positive
- **Confidence**: Tests prove behavior, not just implementation
- **Regression prevention**: Coverage gate catches missing tests
- **Documentation**: Tests serve as executable specs
- **Refactoring safety**: Green tests enable aggressive cleanup

### Negative
- **Slower initial development**: Writing tests first takes time
- **Test maintenance**: Brittle tests slow down changes
- **Learning curve**: Property-based testing, mockall patterns require skill

## Mitigations
- **Templates**: AGENTS.md provides copy-paste test patterns
- **Pair programming**: TDD pairing accelerates learning
- **Pragmatic coverage**: 80% floor, not 100% ceiling — focus on critical paths

## Related
- [CONTEXT.md](../CONTEXT.md) — Domain terms for test scenarios
- `tdd-workflow` skill (ECC)
- `apps/backend/tests/` — Canonical test implementations