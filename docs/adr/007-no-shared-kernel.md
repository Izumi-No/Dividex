# ADR-007: No Shared Kernel — Module-Owned Primitives

## Status
Accepted

## Date
2026-12-13

## Context
The Clean Architecture literature often suggests a "Shared Kernel" for common primitives (Value Objects, Events, Errors, CQRS base types). However, in practice this creates:
- **Premature abstraction**: Common types often diverge per context
- **Coupling**: Changes to shared kernel ripple to all modules
- **Ownership ambiguity**: Who owns `Email`? Identity? User? Billing?
- **Versioning hell**: Shared kernel becomes a bottleneck

Our Identity module already duplicates `Email`, `UserId`, `DomainEvent`, `IdentityError` — and that's intentional.

## Decision
**No shared kernel**. Each bounded context owns its domain primitives entirely.

### What Each Module Owns
| Primitive | Owned By | Example |
|-----------|----------|---------|
| Value Objects | Module | `Email` in Identity, `Money` in Billing, `Weight` in Billing |
| Aggregates | Module | `User` in Identity, `Bill` in Billing, `Household` in Household |
| Domain Events | Module | `UserRegistered` in Identity, `BillCreated` in Billing |
| Domain Errors | Module | `EmailError` in Identity, `MoneyOverflow` in Billing |
| Repository Traits | Module | `UserRepository` in Identity, `BillRepository` in Billing |

### Cross-Module Communication
- **Synchronous**: Port traits in *consumer's* application layer (e.g., `MembershipPort` in Billing, implemented by Household)
- **Asynchronous**: Stringly-typed domain events via Valkey (consumer deserializes `event_type` + payload)

### Code Duplication Strategy
- **Copy-paste-then-specialize**: Start with Identity patterns, adapt to context
- **Macros for boilerplate**: Consider `value_object!` macro if duplication becomes painful
- **Documentation over abstraction**: AGENTS.md shows exact files to copy

## Consequences

### Positive
- **True bounded contexts**: No compile-time coupling between modules
- **Independent evolution**: Billing can change `Money` without touching Identity
- **Clear ownership**: No "who fixes the shared kernel?" debates
- **Simpler mental model**: Each module is a standalone Clean Architecture

### Negative
- **Boilerplate**: Each module repeats VO patterns, event enums, error types
- **Inconsistency risk**: Different validation rules for similar concepts (e.g., Email in Identity vs Billing)
- **No shared tooling**: Can't write generic `Repository<T>` helpers easily

## Mitigations
- **Canonical reference**: Identity module is the gold standard — copy exactly
- **Checklists**: AGENTS.md and PATTERNS.md provide step-by-step templates
- **Code review**: Enforce pattern conformance in PRs
- **Future**: If >3 modules share identical VO (e.g., `Email`), consider a **shared library crate** (not kernel) with explicit versioning

## When to Reconsider
- 3+ modules have identical VO with identical validation
- Cross-module event handling needs type-safe consumer
- Team agrees abstraction pays off (measure: time saved vs. coupling cost)

## Related
- [ADR-001: Clean Architecture Layer Boundaries](./001-clean-architecture-layers.md)
- [ADR-006: Enum-based Domain Events per Module](./006-enum-domain-events.md)
- [CONTEXT.md](../CONTEXT.md) — Module-specific terms
- `docs/clean-architecture.md` (shows future shared kernel as *target*, not current state)