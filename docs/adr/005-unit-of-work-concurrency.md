# ADR-005: Unit of Work with SELECT FOR UPDATE for Concurrency Control

## Status
Accepted

## Date
2026-12-13

## Context
The Identity module's `AuthHandler::refresh_token` has a critical race condition:

1. Request A reads session (valid, not expired)
2. Request B reads same session (valid, not expired)
3. Request A revokes session, creates new session, saves both
4. Request B revokes **already revoked** session, creates another new session
5. Result: Two valid refresh tokens for same user (token reuse attack vector)

We need atomic read-modify-write for session refresh.

Options:
- Application-level mutex (per-session) — doesn't work across instances
- `SELECT FOR UPDATE` (pessimistic locking) — database-native, works across instances
- Optimistic locking (version column) — requires retry logic, more complex
- Redis distributed lock — additional infrastructure, lock expiration risks

## Decision
**`SELECT FOR UPDATE` in `TypedUnitOfWork::find_session_by_id`** for pessimistic locking during token refresh.

### Implementation
```rust
// infrastructure/persistence/unit_of_work.rs
impl TypedUnitOfWork {
    pub async fn find_session_by_id(
        &mut self,
        id: &SessionId,
    ) -> Result<Option<RefreshSession>, UserRepositoryError> {
        let tx = self.transaction().ok_or_else(|| UserRepositoryError::NoTransaction)?;
        
        // SELECT FOR UPDATE locks the row until transaction commits/rolls back
        let row = sqlx::query(
            "SELECT * FROM refresh_sessions WHERE id = $1 FOR UPDATE"
        )
        .bind(id.as_uuid())
        .fetch_optional(&mut **tx)
        .await?;
        
        row.map(|r| RefreshSession::from_row(&r)).transpose()
    }
}
```

### Usage in Handler
```rust
// application/handlers/auth_handler.rs
pub async fn refresh_token(&self, refresh_token: PlainRefreshToken) -> Result<AuthTokens, ApplicationError> {
    let mut uow = self.uow_factory.create().await?;
    
    // This acquires row lock
    let session = uow.find_session_by_id(&session_id).await?
        .ok_or(ApplicationError::SessionNotFound)?;
    
    // Validate, revoke old, create new — all under same lock
    session.revoke()?;
    let new_session = RefreshSession::issue(...)?;
    
    uow.save_session(&new_session).await?;
    uow.commit().await?;  // Lock released here
    
    // Publish events after commit
    for event in new_session.take_events() { ... }
}
```

### Test Validation
Integration test `concurrent_refresh_rotation` spawns 10 concurrent refresh requests with same token — only one succeeds, others get `SessionNotFound` or `SessionRevoked`.

## Consequences

### Positive
- **Database-native**: Works across multiple app instances without coordination
- **Simple**: No retry logic, no lock expiration tuning
- **Correct**: Serializes conflicting refresh attempts at DB level
- **Minimal scope**: Lock held only for duration of single transaction (~ms)

### Negative
- **Contention**: High concurrent refresh on same session queues at DB
- **Deadlock risk**: If multiple locks acquired in different order (mitigated: single-row lock)
- **Connection pooling**: Long transactions hold connections (mitigated: short transactions)

## Alternatives Considered
| Approach | Verdict |
|----------|---------|
| Optimistic locking (version) | Rejected — requires retry loop, more complex for marginal gain |
| Redis lock (`SET NX`) | Rejected — additional failure modes (lock expiry, Redis down) |
| Application mutex (`Mutex<HashMap<SessionId, ()>>`) | Rejected — doesn't work across instances |

## Related
- [ADR-004: Valkey Event Publishing](./004-valkey-event-publishing.md) (outbox in same transaction)
- `apps/backend/tests/integration/identity_flow_test.rs` (concurrent_refresh_rotation test)
- `apps/backend/src/modules/identity/infrastructure/persistence/unit_of_work.rs`