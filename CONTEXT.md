# CONTEXT.md — Domain Language for Dividex

> This document captures the stable domain vocabulary for the Dividex modular monolith. Terms are traceable to code, contracts, and business evidence. Unconfirmed items are marked `needs confirmation`.

---

## Business Context

Dividex is a **household expense management platform** that helps families and shared households track, split, and settle bills. It combines traditional bill management with IoT-based usage monitoring (e.g., water flow sensors in showers) to enable fair, usage-based cost allocation.

---

## Core Terms

| Term | Precise Definition | Avoid in This Context | Evidence/Source |
|------|-------------------|----------------------|-----------------|
| **Household** | A group of people who share expenses. The top-level tenant boundary. All bills, members, devices, and splits belong to exactly one household. | "Family", "Group", "Organization", "Account" | `domain/household/aggregates/household.rs`, `docs/clean-architecture.md` |
| **Member** | A person belonging to a household. Has a role (Admin/Member), a default split weight, and optional IoT device assignments. | "User" (when referring to household membership), "Participant" | `domain/user/aggregates/user.rs` |
| **Bill** | A single expense record for a specific period (e.g., "January 2025 water bill"). Contains items, splits, and a status (Draft → Confirmed → Settled). | "Invoice", "Receipt", "Expense" (generic) | `domain/bill/aggregates/bill.rs` |
| **Bill Item** | A line item within a bill (description, quantity, unit price, category). Sum of item totals must equal bill total. | "Line item", "Product", "Charge" | `domain/bill/entities/bill_item.rs` |
| **Bill Split** | The portion of a bill assigned to a specific member. Has a weight (basis points) and calculated amount. Can be default (from member weight) or custom. | "Share", "Allocation", "Division" | `domain/bill/entities/bill_split.rs` |
| **Bill Type** | A template defining category, default split method, and recurrence for a recurring bill (e.g., "Monthly Water Bill"). | "Category", "Template", "Bill Category" | `domain/bill_type/aggregates/bill_type.rs` |
| **IoT Device** | A physical sensor device registered to a household (e.g., shower flow meter, area presence sensor). Has a type, location, and optional assigned member. | "Sensor", "Device", "Meter" | `domain/iot/aggregates/iot_device.rs` |
| **IoT Reading** | A single telemetry data point from an IoT device (timestamp, flow_ml, duration_sec, temp_c, presence, session_id). | "Measurement", "Data point", "Telemetry" | `domain/iot/entities/iot_reading.rs` |
| **Session** | A contiguous period of device usage (e.g., one shower). Identified by `SessionId`. Readings belong to a session. | "Usage session", "Event" | `domain/iot/value_objects/session_id.rs` |
| **Weight** | A member's proportional share of a bill, expressed in basis points (0–10,000 = 0.00%–100.00%). Sum of all member weights in a household = 10,000. | "Percentage", "Share", "Ratio" | `domain/common/value_objects/weight.rs` |
| **Money** | A monetary amount in BRL, stored as integer cents (no floating point). Supports safe arithmetic (add, sub, mul, div, split_proportional). | "Amount", "Value", "Price" (without currency context) | `domain/common/value_objects/money.rs` |
| **Period** | A closed date interval [start, end] representing a billing month. Used for bill periods, query windows, and split calculations. | "Month", "Date range", "Billing cycle" | `domain/common/value_objects/period.rs` |
| **Split Calculator** | Domain service that computes bill splits from member weights (default) or usage factors (IoT-adjusted). Pure logic, no side effects. | "Splitter", "Allocator", "Divider" | `domain/bill/services/split_calculator.rs` |
| **Usage Analyzer** | Domain service that derives per-user usage factors from IoT readings (e.g., shower water flow per person). | "Usage calculator", "Analytics" | `domain/iot/services/usage_analyzer.rs` |

---

## Concept Relationships

- **Household** 1 — * **Member** (composition; members cannot exist without a household)
- **Household** 1 — * **Bill** (composition)
- **Bill** 1 — * **BillItem** (composition; items deleted with bill)
- **Bill** 1 — * **BillSplit** (composition; splits deleted with bill)
- **Household** 1 — * **BillType** (composition)
- **Household** 1 — * **IoTDevice** (composition)
- **IoTDevice** 1 — * **IoTReading** (composition; readings deleted with device)
- **IoTDevice** * — 1 **Member** (optional assignment; device.location ≠ member.location)
- **Member** — **Weight** (each member has a default weight; sum = 10,000)
- **BillSplit** — **Weight** (split weight can differ from member default = custom split)
- **Bill** — **Period** (bill.period defines the billing month)
- **BillType** — **Bill** (bill references its type for defaults)
- **BillSplit** ← **SplitCalculator** (service computes splits from members/weights)
- **IoTReading** ← **UsageAnalyzer** (service derives usage factors from readings)

---

## Resolved Ambiguities

| Old Expression | Adopted Interpretation | Deprecated Expression |
|----------------|------------------------|----------------------|
| "User" (in household context) | Now consistently means **Member** — a person with household membership | "User" for household member |
| "Split" (noun) | Now consistently means **BillSplit** — the persisted allocation record | "Share", "Allocation" |
| "Weight" | Always **basis points (0–10,000)**, never a raw percentage float | "Percentage" as Weight value |
| "Device" | Now consistently means **IoTDevice** — a registered sensor | "Sensor", "Meter" |
| "Reading" | Now consistently means **IoTReading** — a single telemetry point | "Measurement", "Data point" |
| "Account" | **Not used** — ambiguous between auth account and household membership | "Account" entirely |

---

## Needs Confirmation

| Term or Relationship | Awaiting Confirmation From | Notes |
|----------------------|---------------------------|-------|
| **Guest vs Member distinction** | Product Owner | Can a household have temporary guests with limited bill visibility? Currently all invited = Member. |
| **BillType recurrence rules** | Domain Expert | Does BillType define cron-like recurrence, or is that a separate Scheduler concept? |
| **IoTDevice ownership** | Hardware Team | Can one IoTDevice be shared across households (e.g., building-level meter)? Currently 1:1 household. |
| **Split adjustment audit trail** | Compliance | When custom splits override defaults, is the full history required for dispute resolution? |
| **Multi-currency support** | Product Owner | Money is hardcoded BRL cents. Is multi-currency a future requirement? |

---

## Cross-References

- **ADR-001**: Clean Architecture Layer Boundaries → `docs/adr/001-clean-architecture-layers.md`
- **ADR-002**: PASETO v4.local for Auth Tokens → `docs/adr/002-paseto-auth-tokens.md`
- **ADR-003**: OpenBao/Vault for Secret Management → `docs/adr/003-openbao-secret-management.md`
- **ADR-004**: Valkey Streams for Event Publishing → `docs/adr/004-valkey-event-publishing.md`
- **ADR-005**: Unit of Work with SELECT FOR UPDATE → `docs/adr/005-unit-of-work-concurrency.md`
- **ADR-006**: Enum-based Domain Events per Module → `docs/adr/006-enum-domain-events.md`
- **ADR-007**: No Shared Kernel — Module-Owned Primitives → `docs/adr/007-no-shared-kernel.md`
- **ADR-008**: Feature-Gated Dependencies → `docs/adr/008-feature-gated-deps.md`
- **ADR-009**: Manual DI Composition Root → `docs/adr/009-manual-di-composition-root.md`
- **ADR-010**: TDD Workflow with 80% Coverage → `docs/adr/010-tdd-workflow.md`

---

*Last updated: 2026-12-13. Update when domain language evolves.*