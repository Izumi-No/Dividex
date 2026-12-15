# Dividex — Domain Modeling Guidelines

> Canonical patterns for Value Objects, Entities, Aggregates, Transactional Boundaries, and Messaging. Based on the Identity module implementation and target architecture.

---

## 1. Value Objects (Objetos de Valor)

### Definition
Immutable, validated, side-effect-free types that represent **concepts with no identity**. Two VOs with same value are equal.

### Canonical Pattern (from `Email`, `UserId`, `Money`, `Weight`)

```rust
// domain/value_objects/email.rs
use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Email(String);  // Private inner field

#[derive(Debug, Error, PartialEq, Eq)]
pub enum EmailError {
    #[error("Email cannot be empty")]
    Empty,
    #[error("Invalid email format: {0}")]
    InvalidFormat(String),
}

impl Email {
    // Private validation — single source of truth
    fn validate(value: &str) -> Result<(), EmailError> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(EmailError::Empty);
        }
        // RFC 5322 simplified regex
        let email_regex = regex::Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$").unwrap();
        if !email_regex.is_match(trimmed) {
            return Err(EmailError::InvalidFormat(value.to_string()));
        }
        Ok(())
    }

    // Public getters
    pub fn as_str(&self) -> &str { &self.0 }
}

impl TryFrom<String> for Email {
    type Error = EmailError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        let normalized = value.trim().to_ascii_lowercase();
        Self::validate(&normalized)?;
        Ok(Self(normalized))
    }
}

impl TryFrom<&str> for Email {
    type Error = EmailError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::try_from(value.to_string())
    }
}

impl std::str::FromStr for Email {
    type Err = EmailError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s)
    }
}

// Ergonomic traits
impl AsRef<str> for Email { fn as_ref(&self) -> &str { &self.0 } }
impl std::borrow::Borrow<str> for Email { fn borrow(&self) -> &str { &self.0 } }
impl fmt::Display for Email { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}", self.0) } }

// Sensitive types REDACT Debug
impl fmt::Debug for PlainPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PlainPassword([REDACTED])")
    }
}

// ID types use Uuid::now_v7() (time-ordered) as default
impl Default for UserId {
    fn default() -> Self { Self(Uuid::now_v7()) }
}
```

### VO Checklist (Mandatory)

| Requirement | Example |
|-------------|---------|
| `#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]` | ✅ |
| Private inner field (`struct Email(String)`) | ✅ |
| `TryFrom<String>` + `TryFrom<&str>` + `FromStr` | ✅ |
| Private `validate(&str) -> Result<(), VOError>` | ✅ |
| `AsRef<str>` + `Borrow<str>` + `Display` | ✅ |
| `Default` for IDs (`Uuid::now_v7()`) | ✅ |
| `Debug` redacts secrets (`[REDACTED]`) | ✅ |
| Unit tests (property-based with `proptest`) | ✅ |

### Anti-Patterns
| ❌ Don't | ✅ Do |
|----------|-------|
| Public fields | Private + getters |
| Validation in multiple places | Single private `validate()` |
| `String`/`Uuid` directly in domain | Wrap in VO |
| Mutable VOs | Immutable (`Clone` only) |
| `panic!` in validation | Return `Result` |

---

## 2. Entities (Entidades)

### Definition
Objects with **identity** that persists over time. Distinguished by ID, not by attribute values. Can be aggregate roots or internal entities.

### Internal Entity Pattern (from `BillItem`, `BillSplit`, `IoTReading`)

```rust
// domain/bill/entities/bill_item.rs
use crate::domain::common::value_objects::{Money, ItemCategory};
use uuid::Uuid;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillItem {
    id: Uuid,
    bill_id: Uuid,
    description: String,
    quantity: Decimal,        // NUMERIC(10,3)
    unit_price: Money,
    total_price: Money,
    category: Option<ItemCategory>,
    metadata: serde_json::Value,
}

impl BillItem {
    // Factory with validation
    pub fn new(
        bill_id: Uuid,
        description: String,
        quantity: Decimal,
        unit_price: Money,
        category: Option<ItemCategory>,
        metadata: serde_json::Value,
    ) -> Result<Self, DomainError> {
        if quantity <= Decimal::ZERO {
            return Err(DomainError::InvalidQuantity);
        }
        let total_price = unit_price.mul(quantity)?;  // Safe arithmetic
        
        Ok(BillItem {
            id: Uuid::new_v4(),  // New ID on creation
            bill_id,
            description,
            quantity,
            unit_price,
            total_price,
            category,
            metadata,
        })
    }

    // Getters (no setters — mutate via methods)
    pub fn id(&self) -> Uuid { self.id }
    pub fn bill_id(&self) -> Uuid { self.bill_id }
    pub fn description(&self) -> &str { &self.description }
    pub fn quantity(&self) -> Decimal { self.quantity }
    pub fn unit_price(&self) -> Money { self.unit_price }
    pub fn total_price(&self) -> Money { self.total_price }
    pub fn category(&self) -> Option<&ItemCategory> { self.category.as_ref() }
    pub fn metadata(&self) -> &serde_json::Value { &self.metadata }

    // Consistency validation
    pub fn validate_consistency(&self) -> Result<(), DomainError> {
        let expected = self.unit_price.mul(self.quantity)?;
        if expected != self.total_price {
            return Err(DomainError::ItemPriceMismatch);
        }
        Ok(())
    }
}
```

### Entity Rules
- **ID assigned on creation** (`Uuid::new_v4()` or `Uuid::now_v7()`)
- **No setters** — state changes via explicit methods
- **Validation in factory** — invalid state unrepresentable
- **Consistency methods** — `validate_consistency()` for cross-field invariants
- **Serializable** — for event payloads, caching

---

## 3. Aggregates (Agregados / Aggregate Roots)

### Definition
**Consistency boundary** — cluster of entities/VOs treated as a unit. External references **only** to aggregate root ID. Enforces invariants across the cluster.

### Aggregate Root Pattern (from `User`, `Bill`, `Household`, `IoTDevice`)

```rust
// domain/bill/aggregates/bill.rs
use crate::domain::bill::entities::{BillItem, BillSplit};
use crate::domain::bill::value_objects::{BillStatus, BillCategory};
use crate::domain::common::value_objects::{Money, Period};
use crate::domain::common::events::{BillCreated, BillConfirmed, BillSettled, BillSplitRecalculated};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Bill {
    id: Uuid,
    household_id: Uuid,
    bill_type_id: Uuid,
    period: Period,
    total_amount: Money,
    status: BillStatus,
    notes: Option<String>,
    created_by: Uuid,
    items: Vec<BillItem>,
    splits: Vec<BillSplit>,
    created_at: DateTime<Utc>,
    confirmed_at: Option<DateTime<Utc>>,
    settled_at: Option<DateTime<Utc>>,
    
    // Domain events (NOT persisted)
    events: Vec<Box<dyn DomainEvent>>,
}

impl Bill {
    // ===== FACTORY: New aggregate (EMITS EVENT) =====
    pub fn create_draft(
        household_id: Uuid,
        bill_type_id: Uuid,
        period: Period,
        total_amount: Money,
        notes: Option<String>,
        created_by: Uuid,
        items: Vec<BillItem>,
        splits: Vec<BillSplit>,
    ) -> Result<Self, DomainError> {
        // Cross-entity invariants
        Self::validate_splits(&splits, total_amount)?;
        Self::validate_items_sum(&items, total_amount)?;
        
        let bill = Bill {
            id: Uuid::new_v4(),
            household_id,
            bill_type_id,
            period,
            total_amount,
            status: BillStatus::Draft,
            notes,
            created_by,
            items,
            splits,
            created_at: Utc::now(),
            confirmed_at: None,
            settled_at: None,
            events: vec![],
        };
        
        // Emit event for NEW aggregate
        bill.add_event(Box::new(BillCreated {
            bill_id: bill.id,
            household_id,
            total_amount,
            created_by,
            occurred_at: Utc::now(),
        }));
        
        Ok(bill)
    }

    // ===== FACTORY: Rehydrate from DB (NO EVENTS) =====
    pub fn reconstruct(
        id: Uuid,
        household_id: Uuid,
        bill_type_id: Uuid,
        period: Period,
        total_amount: Money,
        status: BillStatus,
        notes: Option<String>,
        created_by: Uuid,
        items: Vec<BillItem>,
        splits: Vec<BillSplit>,
        created_at: DateTime<Utc>,
        confirmed_at: Option<DateTime<Utc>>,
        settled_at: Option<DateTime<Utc>>,
    ) -> Self {
        Bill {
            id,
            household_id,
            bill_type_id,
            period,
            total_amount,
            status,
            notes,
            created_by,
            items,
            splits,
            created_at,
            confirmed_at,
            settled_at,
            events: vec![],  // Empty — no events for existing data
        }
    }

    // ===== COMMAND METHODS: Mutate + Emit =====
    pub fn confirm(&mut self) -> Result<(), DomainError> {
        match self.status {
            BillStatus::Draft => {
                self.status = BillStatus::Confirmed;
                self.confirmed_at = Some(Utc::now());
                self.add_event(Box::new(BillConfirmed {
                    bill_id: self.id,
                    household_id: self.household_id,
                    occurred_at: Utc::now(),
                }));
                Ok(())
            }
            BillStatus::Confirmed => Err(DomainError::BillAlreadyConfirmed),
            BillStatus::Settled => Err(DomainError::BillAlreadySettled),
        }
    }

    pub fn settle(&mut self) -> Result<(), DomainError> {
        match self.status {
            BillStatus::Confirmed => {
                self.status = BillStatus::Settled;
                self.settled_at = Some(Utc::now());
                self.add_event(Box::new(BillSettled {
                    bill_id: self.id,
                    household_id: self.household_id,
                    occurred_at: Utc::now(),
                }));
                Ok(())
            }
            BillStatus::Draft => Err(DomainError::BillNotConfirmed),
            BillStatus::Settled => Err(DomainError::BillAlreadySettled),
        }
    }

    pub fn recalculate_splits(&mut self, new_splits: Vec<BillSplit>) -> Result<(), DomainError> {
        Self::validate_splits(&new_splits, self.total_amount)?;
        self.splits = new_splits;
        self.add_event(Box::new(BillSplitRecalculated {
            bill_id: self.id,
            household_id: self.household_id,
            occurred_at: Utc::now(),
        }));
        Ok(())
    }

    // ===== EVENT DRAIN (called by handler after persist) =====
    pub fn take_events(&mut self) -> Vec<Box<dyn DomainEvent>> {
        std::mem::take(&mut self.events)
    }

    // ===== PRIVATE HELPERS =====
    fn add_event(&mut self, event: Box<dyn DomainEvent>) {
        self.events.push(event);
    }

    fn validate_splits(splits: &[BillSplit], total: Money) -> Result<(), DomainError> {
        let total_weight: u32 = splits.iter().map(|s| s.weight().value()).sum();
        if total_weight != 10000 {
            return Err(DomainError::InvalidWeightSum);
        }
        let sum: Money = splits.iter()
            .try_fold(Money::ZERO, |acc, s| acc.add(s.amount_calculated()))?;
        if sum != total {
            return Err(DomainError::SplitAmountMismatch);
        }
        Ok(())
    }

    fn validate_items_sum(items: &[BillItem], total: Money) -> Result<(), DomainError> {
        let sum: Money = items.iter()
            .try_fold(Money::ZERO, |acc, i| acc.add(i.total_price()))?;
        if sum != total {
            return Err(DomainError::ItemsTotalMismatch);
        }
        Ok(())
    }

    // Getters
    pub fn id(&self) -> Uuid { self.id }
    pub fn household_id(&self) -> Uuid { self.household_id }
    pub fn status(&self) -> BillStatus { self.status }
    pub fn total_amount(&self) -> Money { self.total_amount }
    pub fn splits(&self) -> &[BillSplit] { &self.splits }
    pub fn items(&self) -> &[BillItem] { &self.items }
}
```

### Aggregate Rules (Mandatory)

| Rule | Description |
|------|-------------|
| **Factory `create_*`** | Creates new aggregate, emits event, validates invariants |
| **Factory `reconstruct`/`rehydrate`** | Loads existing data, **NO events**, trusts DB consistency |
| **Command methods** | `fn do_something(&mut self, ...) -> Result<(), DomainError>` — mutates + emits |
| **Private `events` field** | `Vec<DomainEvent>` or `Vec<Box<dyn DomainEvent>>` — NOT persisted |
| **`take_events()`** | Drains events after successful persistence |
| **Invariants in commands** | Not in getters, not in factories (except `create_*`) |
| **No public setters** | State changes only via command methods |

### Anti-Patterns
| ❌ Don't | ✅ Do |
|----------|-------|
| Emit events in `reconstruct` | Events only from `create_*` / command methods |
| Mutate aggregate after `reconstruct` without command | Use command methods |
| Persist `events` field | Call `take_events()` after save |
| Put business logic in handlers | Logic lives in aggregate |
| Reference child entity IDs externally | Only aggregate root ID crosses boundaries |

---

## 4. Transactional Patterns

### Unit of Work (from Identity module)

```rust
// infrastructure/persistence/unit_of_work.rs
pub struct TypedUnitOfWork {
    tx: UnsafeCell<Option<Transaction<'static, sqlx::Postgres>>>,
}

impl TypedUnitOfWork {
    // Inherent methods (avoid trait ambiguity with sqlx 0.9)
    pub async fn save_user(&mut self, user: &User) -> Result<(), UserRepositoryError> { ... }
    pub async fn find_user_by_id(&mut self, id: &UserId) -> Result<Option<User>, UserRepositoryError> { ... }
    pub async fn find_user_by_email(&mut self, email: &Email) -> Result<Option<User>, UserRepositoryError> { ... }
    
    pub async fn save_session(&mut self, session: &RefreshSession) -> Result<(), UserRepositoryError> { ... }
    pub async fn find_session_by_id(&mut self, id: &SessionId) -> Result<Option<RefreshSession>, UserRepositoryError> {
        // SELECT FOR UPDATE — prevents concurrent refresh race
        let tx = self.transaction().ok_or_else(|| UserRepositoryError::NoTransaction)?;
        sqlx::query("SELECT * FROM refresh_sessions WHERE id = $1 FOR UPDATE")
            .bind(id.as_uuid())
            .fetch_optional(&mut **tx)
            .await?
            .map(|r| RefreshSession::from_row(&r))
            .transpose()
    }
    
    // Transaction control
    pub fn transaction(&mut self) -> Option<&mut Transaction<'static, sqlx::Postgres>> { ... }
    pub async fn commit(self) -> Result<(), sqlx::Error> { ... }
    pub async fn rollback(self) -> Result<(), sqlx::Error> { ... }
}
```

### Outbox Pattern (Atomic Persistence + Publishing)

```
┌─────────────────────────────────────────────────────────────┐
│                    SINGLE TRANSACTION                       │
├─────────────────────────────────────────────────────────────┤
│  1. Handler calls aggregate command                         │
│  2. Handler calls uow.save_user(user)                       │
│  3. Handler calls uow.save_session(session)                 │
│  4. TransactionalEventPublisher writes to `outbox` table    │
│  5. uow.commit() — ALL OR NOTHING                           │
└─────────────────────────────────────────────────────────────┘
                              ↓
┌─────────────────────────────────────────────────────────────┐
│              BACKGROUND TASK (OutboxPublisher)              │
├─────────────────────────────────────────────────────────────┤
│  1. Poll `outbox` table for unpublished events              │
│  2. Publish to Valkey Stream (with retry/DLQ)               │
│  3. Mark outbox rows as published                           │
└─────────────────────────────────────────────────────────────┘
```

### TransactionalEventPublisher (Port)

```rust
// application/ports/event_publisher.rs
#[async_trait]
pub trait TransactionalEventPublisher: Send + Sync {
    async fn save_events(&mut self, events: Vec<DomainEvent>) -> Result<(), EventPublishError>;
}

// infrastructure/persistence/transactional_publisher.rs
pub struct TransactionalEventPublisher {
    tx: UnsafeCell<Option<Transaction<'static, sqlx::Postgres>>>,
}

#[async_trait]
impl TransactionalEventPublisher for TransactionalEventPublisher {
    async fn save_events(&mut self, events: Vec<DomainEvent>) -> Result<(), EventPublishError> {
        let tx = self.transaction().ok_or(EventPublishError::NoTransaction)?;
        for event in events {
            sqlx::query(
                "INSERT INTO outbox (aggregate_type, aggregate_id, event_type, payload) VALUES ($1, $2, $3, $4)"
            )
            .bind(event.aggregate_type())
            .bind(event.aggregate_id().to_string())
            .bind(event.event_type())
            .bind(serde_json::to_string(&event)?)
            .execute(&mut **tx)
            .await?;
        }
        Ok(())
    }
}
```

### Concurrency Control: SELECT FOR UPDATE

```rust
// In TypedUnitOfWork::find_session_by_id
pub async fn find_session_by_id(&mut self, id: &SessionId) -> Result<Option<RefreshSession>, UserRepositoryError> {
    let tx = self.transaction().ok_or_else(|| UserRepositoryError::NoTransaction)?;
    
    // ROW LOCK — blocks other transactions until commit/rollback
    let row = sqlx::query(
        "SELECT * FROM refresh_sessions WHERE id = $1 FOR UPDATE"
    )
    .bind(id.as_uuid())
    .fetch_optional(&mut **tx)
    .await?;
    
    row.map(|r| RefreshSession::from_row(&r)).transpose()
}
```

**Use when**: Read-modify-write on same entity under concurrency (token refresh, inventory decrement, balance transfer).

---

## 5. Messaging Patterns

### Event Publisher Port

```rust
// application/ports/event_publisher.rs
#[async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError>;
}
```

### ValkeyEventPublisher Implementation

```rust
// infrastructure/messaging/valkey_publisher.rs
use redis::{aio::ConnectionManager, AsyncCommands};
use tokio::sync::Mutex;
use std::sync::Arc;
use std::time::Duration;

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
            self.publish_with_retry(&event).await?;
        }
        Ok(())
    }
}

impl ValkeyEventPublisher {
    async fn publish_with_retry(&self, event: &DomainEvent) -> Result<(), EventPublishError> {
        let payload = serde_json::to_string(event)?;
        let mut attempt = 0;
        
        loop {
            let mut conn = self.conn.lock().await;
            let result: redis::RedisResult<()> = conn.xadd(
                &self.stream_key, "*", &[
                    ("event_type", event.event_type()),
                    ("aggregate_type", event.aggregate_type()),
                    ("aggregate_id", event.aggregate_id().to_string()),
                    ("payload", &payload),
                    ("occurred_at", Utc::now().to_rfc3339()),
                ]
            ).await;
            
            match result {
                Ok(_) => {
                    tracing::info!(event_type = event.event_type(), "Event published");
                    return Ok(());
                }
                Err(e) if attempt < self.max_retries => {
                    attempt += 1;
                    let backoff = self.base_backoff * 2_u32.pow(attempt - 1);
                    tracing::warn!(event_type = event.event_type(), attempt, %e, "Publish failed, retrying");
                    drop(conn);  // Release lock during backoff
                    tokio::time::sleep(backoff).await;
                }
                Err(e) => {
                    // Dead letter
                    self.send_to_dlq(event, &payload, &e).await?;
                    return Err(EventPublishError::MaxRetriesExceeded);
                }
            }
        }
    }
    
    async fn send_to_dlq(&self, event: &DomainEvent, payload: &str, error: &redis::RedisError) -> Result<(), EventPublishError> {
        let mut conn = self.conn.lock().await;
        conn.xadd(&self.dead_letter_key, "*", &[
            ("event_type", event.event_type()),
            ("aggregate_type", event.aggregate_type()),
            ("aggregate_id", event.aggregate_id().to_string()),
            ("payload", payload),
            ("error", &error.to_string()),
            ("failed_at", Utc::now().to_rfc3339()),
        ]).await?;
        tracing::error!(event_type = event.event_type(), %error, "Event moved to DLQ");
        Ok(())
    }
}
```

### Consumer Pattern (Stringly-Typed)

```rust
// Other modules consume via event_type string
pub async fn handle_identity_events(consumer: &mut ValkeyConsumer) {
    while let Some(entry) = consumer.read_next().await {
        let event_type: String = entry.get("event_type").unwrap();
        let payload: String = entry.get("payload").unwrap();
        
        match event_type.as_str() {
            "user.registered" => {
                let event: UserRegistered = serde_json::from_str(&payload)?;
                handle_user_registered(event).await?;
            }
            "session.revoked" => {
                let event: SessionRevoked = serde_json::from_str(&payload)?;
                handle_session_revoked(event).await?;
            }
            _ => tracing::warn!(event_type, "Unknown event type"),
        }
        
        consumer.ack(entry.id).await?;
    }
}
```

### Messaging Checklist

| Requirement | Implementation |
|-------------|----------------|
| Port in `application/ports/` | `EventPublisher` trait |
| Retry with exponential backoff | `max_retries`, `base_backoff` config |
| Dead letter queue | Separate stream key (`:dlq`) |
| Structured logging | `tracing` with event_type, aggregate_id, retries |
| Serialization | `serde_json` (payload) + stream fields |
| Idempotency | Consumer tracks processed event IDs |
| Ordering | Per-aggregate via `aggregate_id` |

---

## 6. Module Creation Checklist

When creating a new bounded context (e.g., `household`, `billing`, `iot`):

### Domain Layer
- [ ] Value Objects (copy `email.rs` pattern)
- [ ] Aggregates (copy `user.rs` pattern: `create_*`, `reconstruct`, commands, `take_events`)
- [ ] Internal Entities (copy `bill_item.rs` pattern)
- [ ] Domain Events (enum per module, `event_type()`, `aggregate_type()`, `aggregate_id()`)
- [ ] Domain Errors (thiserror, module-scoped)
- [ ] Domain Services (stateless, pure logic)
- [ ] Repository Traits (in `domain/repositories/`)

### Application Layer
- [ ] Commands (with `try_from_input`)
- [ ] Queries (separate structs + `Query` trait)
- [ ] Ports (RepositoryPort, EventPublisher, external services)
- [ ] Handlers (generic over ports, orchestration only)
- [ ] DTOs (Input: garde validation; Output: pure primitives)
- [ ] ApplicationError (wraps domain + port errors)

### Infrastructure Layer
- [ ] SQLx Repositories (implement domain traits)
- [ ] ValkeyEventPublisher (or Kafka)
- [ ] External clients (OCR, MQTT, Email)
- [ ] Migrations (sqlx migrate)

### API Layer
- [ ] Routes (Axum, garde validation, utoipa schemas)
- [ ] Error mapping (ApplicationError → HTTP status)

### Tests
- [ ] Domain: proptest (100% VO coverage)
- [ ] Application: mockall (95%+ handler coverage)
- [ ] Integration: testcontainers (PG, Valkey)
- [ ] Contract: OpenAPI validation

### Integration
- [ ] Add to `main.rs` composition root
- [ ] Add k6 load test script
- [ ] Update CI workflow

---

## 7. Key Pragmatic Decisions Summary

| Decision | Rationale |
|----------|-----------|
| **No Shared Kernel** | Avoids premature abstraction; each module owns its primitives |
| **No Full CQRS** | Single handler per aggregate for reads + writes; commands explicit, queries as methods |
| **PASETO v4.local** | Modern, secure; symmetric keys simpler than JWKS |
| **OpenBao/Vault** | Centralized secret management; key rotation without redeploy |
| **Valkey Streams** | Better performance than PG outbox; native retry/DLQ |
| **UnitOfWork + SELECT FOR UPDATE** | Prevents lost updates on concurrent refresh without app-level locks |
| **Outbox Pattern** | Guarantees at-least-once delivery; no dual-write problem |
| **Feature-gated deps** | Faster CI for minimal builds; optional observability/docs |
| **Manual DI in main.rs** | Explicit, no framework magic; easy to understand and debug |
| **Enum-based Domain Events** | Simpler than trait objects; exhaustive matching, serde-friendly |

---

*These guidelines reflect the patterns established in the Identity module. Update when patterns evolve.*