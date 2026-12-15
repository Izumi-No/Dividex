# ADR-009: Manual DI Composition Root in main.rs

## Status
Accepted

## Date
2026-12-13

## Context
We need to wire dependencies (repositories, handlers, publishers, infrastructure services) into the application. Options:
- **DI Framework** (e.g., `di` crate, `shaku`) — runtime reflection, magic, harder to debug
- **Macro-based** (e.g., `inject` attribute) — compile-time but opaque
- **Manual wiring in main.rs** — explicit, debuggable, no framework

## Decision
**Manual dependency injection** with `main.rs` as the **composition root**. No DI framework.

### Pattern
```rust
// main.rs
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 1. Configuration
    let settings = Settings::new()?;

    // 2. Connections (pools, clients)
    let pg_pool = PgPool::connect(&settings.database.url).await?;
    let valkey_conn = ConnectionManager::new(redis::Client::open(&settings.valkey.url)?).await?;
    let vault_client = OpenBaoClient::new(&settings.vault)?;

    // 3. Infrastructure services (leaf dependencies)
    let hasher = Arc::new(Argon2PasswordHasher::new());
    let paseto_keys = vault_client.get_paseto_keys().await?;
    let event_publisher = Arc::new(ValkeyEventPublisher::new(valkey_conn, ...));

    // 4. Repositories (implement ports)
    let user_repo = Arc::new(SqlxUserRepository::new(pg_pool.clone()));
    let session_repo = Arc::new(SqlxSessionRepository::new(pg_pool.clone()));

    // 5. Event publisher (transactional for outbox)
    let tx_publisher = Arc::new(TransactionalEventPublisher::new(pg_pool.clone()));

    // 6. Handlers (inject ports via generics)
    let auth_handler = Arc::new(AuthHandler::new(
        user_repo.clone(),
        session_repo.clone(),
        tx_publisher.clone(),
        hasher.clone(),
        settings.auth.access_token_ttl,
        settings.auth.refresh_token_ttl,
        paseto_keys.clone(),
    ));

    let user_handler = Arc::new(UserHandler::new(
        user_repo,
        tx_publisher,
        hasher,
    ));

    // 7. Routes (inject handlers)
    let app = Router::new()
        .nest("/auth", auth_routes(auth_handler.clone(), user_handler.clone(), paseto_keys.clone()))
        .nest("/users", user_routes(user_handler.clone(), paseto_keys));

    // 8. Observability (conditional)
    #[cfg(feature = "observability")]
    let app = app.layer(metrics_middleware).layer(trace_layer());

    // 9. Health routes
    #[cfg(feature = "observability")]
    let app = app.merge(health_routes(pg_pool, event_publisher, vault_client));

    // 10. Serve
    let listener = TcpListener::bind(&settings.server.addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
```

### Handler Generics
```rust
// application/handlers/auth_handler.rs
pub struct AuthHandler<R, S, P, H>
where
    R: UserRepository,
    S: SessionRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    user_repo: Arc<R>,
    session_repo: Arc<S>,
    publisher: Arc<P>,
    hasher: Arc<H>,
    // ... config
}

impl<R, S, P, H> AuthHandler<R, S, P, H>
where
    R: UserRepository,
    S: SessionRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    pub fn new(
        user_repo: Arc<R>,
        session_repo: Arc<S>,
        publisher: Arc<P>,
        hasher: Arc<H>,
        // ...
    ) -> Self { ... }
}
```

## Consequences

### Positive
- **Explicit**: Every dependency visible in one file
- **Debuggable**: Set breakpoints, inspect values, no "magic"
- **Testable**: Handlers generic over ports — easy to mock in unit tests
- **No framework**: Zero runtime overhead, no reflection, no proc-macros
- **Refactor-friendly**: Change wiring by editing main.rs, not config files

### Negative
- **Boilerplate**: More lines of wiring code
- **Manual updates**: Adding a handler requires editing main.rs
- **No auto-wiring**: Can't "scan" for implementations

## Mitigations
- **Future**: Extract `di/container.rs` when module count > 5 (see ADR-001 target)
- **Current**: Identity module is small enough that manual wiring is clear

## Related
- [ADR-001: Clean Architecture Layer Boundaries](./001-clean-architecture-layers.md)
- [ADR-008: Feature-Gated Dependencies](./008-feature-gated-deps.md)
- `apps/backend/src/main.rs`
- Target: `docs/clean-architecture.md` shows `di/container.rs` as future evolution