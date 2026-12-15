# ADR-004: Valkey Streams for Event Publishing

## Status
Accepted

## Date
2026-12-13

## Context
We need reliable, ordered event publishing from the Identity module (and future modules) for:
- Cross-module communication (async)
- Audit trails
- Integration with external systems

Options considered:
- **PostgreSQL Outbox Table** — transactional, but polling overhead, DB bloat
- **Kafka** — heavy, operational complexity, overkill for current scale
- **RabbitMQ** — good but another broker to operate
- **Valkey/Redis Streams** — native streams, consumer groups, built-in retry/DLQ, already in stack for caching

## Decision
**Valkey Streams (Redis Streams)** with **Outbox Pattern** for at-least-once delivery.

### Architecture
```
Handler → UnitOfWork (transaction) → Repositories + Outbox Table
                                              ↓ (background poller)
                                        OutboxPublisher → Valkey Stream
                                              ↓ (consumer groups)
                                        Other modules / external
```

### Stream Format
```
Stream Key: identity:events
Entry:
  - event_type: "user.registered"
  - aggregate_type: "user"
  - aggregate_id: "<user_id>"
  - payload: { ... } (JSON)
  - occurred_at: "2026-12-13T15:30:00Z"
```

### ValkeyEventPublisher Features
- **Retry**: Exponential backoff (configurable `max_retries`, `base_backoff_ms`)
- **Dead Letter Queue**: Failed events → `identity:events:dlq` after max retries
- **Idempotency**: Consumer tracks processed event IDs
- **Ordering**: Per-aggregate ordering via `aggregate_id` as stream ID hint
- **Observability**: Structured logging (event_type, aggregate_id, retries, duration)

### Configuration (YAML)
```yaml
valkey:
  url: "redis://:valkey@127.0.0.1:6379"
  stream_name: "identity:events"
  max_retries: 3
  base_backoff_ms: 100
  dead_letter_key: "identity:events:dlq"
```

## Consequences

### Positive
- Low latency (< 1ms local)
- Native consumer groups for horizontal scaling
- Built-in retention/trim policies
- No separate broker (Valkey already in stack for caching/sessions)
- Simpler than Kafka for current throughput needs

### Negative
- Not durable across Valkey restarts without AOF/RDB (mitigated by outbox table)
- No built-in exactly-once (at-least-once with idempotent consumers)
- Stream trimming must be configured to avoid memory growth

## Implementation
- **Port**: `EventPublisher` trait in `application/ports/event_publisher.rs`
- **Transactional Publisher**: `TransactionalEventPublisher` writes to `outbox` table in same transaction as aggregates
- **Background Publisher**: `OutboxPublisher` polls outbox table → publishes to Valkey → marks published
- **Runner**: Started in `main.rs` as background task

## Related
- [ADR-005: Unit of Work with SELECT FOR UPDATE](./005-unit-of-work-concurrency.md)
- [ADR-006: Enum-based Domain Events per Module](./006-enum-domain-events.md)
- `apps/backend/src/modules/identity/infrastructure/messaging/`