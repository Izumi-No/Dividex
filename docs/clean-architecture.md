# Dividex — Clean Architecture Design

> **Princípio**: Domain layer puro (sem dependências externas), Application layer orquestra, Infrastructure implementa interfaces, Interface adapta para HTTP/CLI.

---

## Estrutura de Pastas (Rust)

```
apps/api/src/
├── domain/                    # 🟢 PURE - Zero deps externas
│   ├── common/                # Value objects, events, errors compartilhados
│   │   ├── value_objects/
│   │   │   ├── money.rs       # Money (BRL, centavos)
│   │   │   ├── weight.rs      # Weight (0-10000, 2 casas)
│   │   │   ├── percentage.rs  # Percentage (0-100)
│   │   │   ├── email.rs       # Email validado
│   │   │   ├── document.rs    # CPF/CNPJ
│   │   │   └── period.rs      # Period (start, end)
│   │   ├── events/
│   │   │   ├── domain_event.rs
│   │   │   ├── bill_events.rs
│   │   │   ├── user_events.rs
│   │   │   └── iot_events.rs
│   │   └── errors/
│   │       ├── domain_error.rs
│   │       └── validation_error.rs
│   │
│   ├── household/             # Aggregate Root: Household
│   │   ├── aggregates/
│   │   │   └── household.rs
│   │   ├── entities/
│   │   │   └── settings.rs
│   │   ├── value_objects/
│   │   │   └── household_name.rs
│   │   ├── repositories/
│   │   │   └── household_repository.rs (trait)
│   │   ├── services/
│   │   │   └── household_domain_service.rs
│   │   └── events/
│   │       └── household_created.rs
│   │
│   ├── user/                  # Aggregate Root: User
│   │   ├── aggregates/
│   │   │   └── user.rs
│   │   ├── value_objects/
│   │   │   ├── user_name.rs
│   │   │   ├── password_hash.rs
│   │   │   └── user_role.rs
│   │   ├── repositories/
│   │   │   └── user_repository.rs
│   │   ├── services/
│   │   │   └── user_domain_service.rs
│   │   └── events/
│   │       ├── user_invited.rs
│   │       └── user_weight_changed.rs
│   │
│   ├── bill/                  # Aggregate Root: Bill
│   │   ├── aggregates/
│   │   │   └── bill.rs
│   │   ├── entities/
│   │   │   ├── bill_item.rs
│   │   │   └── bill_split.rs
│   │   ├── value_objects/
│   │   │   ├── bill_status.rs
│   │   │   ├── bill_category.rs
│   │   │   ├── item_category.rs
│   │   │   └── split_weight.rs
│   │   ├── repositories/
│   │   │   ├── bill_repository.rs
│   │   │   ├── bill_type_repository.rs
│   │   │   └── bill_item_repository.rs
│   │   ├── services/
│   │   │   ├── bill_domain_service.rs
│   │   │   └── split_calculator.rs
│   │   └── events/
│   │       ├── bill_created.rs
│   │       ├── bill_confirmed.rs
│   │       ├── bill_settled.rs
│   │       └── bill_split_recalculated.rs
│   │
│   ├── bill_type/             # Aggregate Root: BillType
│   │   ├── aggregates/
│   │   │   └── bill_type.rs
│   │   ├── value_objects/
│   │   │   └── bill_type_config.rs
│   │   ├── repositories/
│   │   │   └── bill_type_repository.rs
│   │   └── services/
│   │       └── bill_type_domain_service.rs
│   │
│   └── iot/                   # Aggregate Root: IoTDevice
│       ├── aggregates/
│       │   └── iot_device.rs
│       ├── entities/
│       │   └── iot_reading.rs
│       ├── value_objects/
│       │   ├── device_type.rs
│       │   ├── device_location.rs
│       │   ├── sensor_reading.rs
│       │   └── session_id.rs
│       ├── repositories/
│       │   ├── iot_device_repository.rs
│       │   └── iot_reading_repository.rs
│       ├── services/
│       │   ├── iot_domain_service.rs
│       │   └── usage_analyzer.rs
│       └── events/
│           ├── device_registered.rs
│           ├── readings_received.rs
│           └── session_completed.rs
│
├── application/               # 🟡 USE CASES - Orquestração
│   ├── common/
│   │   ├── dto/
│   │   ├── interfaces/
│   │   │   ├── unit_of_work.rs
│   │   │   ├── event_publisher.rs
│   │   │   ├── ocr_service.rs
│   │   │   └── notification_service.rs
│   │   └── errors/
│   │       └── application_error.rs
│   │
│   ├── household/
│   │   ├── commands/
│   │   │   ├── create_household.rs
│   │   │   └── update_household_settings.rs
│   │   ├── queries/
│   │   │   └── get_household.rs
│   │   └── ports/
│   │       └── household_repository_port.rs
│   │
│   ├── user/
│   │   ├── commands/
│   │   │   ├── invite_user.rs
│   │   │   ├── update_user_role.rs
│   │   │   ├── update_user_weight.rs
│   │   │   └── remove_user.rs
│   │   ├── queries/
│   │   │   ├── get_user.rs
│   │   │   ├── list_users.rs
│   │   │   └── get_user_balance.rs
│   │   └── ports/
│   │       └── user_repository_port.rs
│   │
│   ├── bill/
│   │   ├── commands/
│   │   │   ├── create_bill.rs
│   │   │   ├── create_bill_from_ocr.rs
│   │   │   ├── confirm_bill.rs
│   │   │   ├── settle_bill.rs
│   │   │   ├── update_bill_splits.rs
│   │   │   └── recalculate_splits.rs
│   │   ├── queries/
│   │   │   ├── get_bill.rs
│   │   │   ├── list_bills.rs
│   │   │   ├── get_monthly_balances.rs
│   │   │   ├── get_spending_by_category.rs
│   │   │   └── get_bill_summary.rs
│   │   └── ports/
│   │       ├── bill_repository_port.rs
│   │       ├── bill_type_repository_port.rs
│   │       └── ocr_service_port.rs
│   │
│   ├── bill_type/
│   │   ├── commands/
│   │   │   ├── create_bill_type.rs
│   │   │   ├── update_bill_type.rs
│   │   │   └── delete_bill_type.rs
│   │   ├── queries/
│   │   │   ├── get_bill_type.rs
│   │   │   └── list_bill_types.rs
│   │   └── ports/
│   │       └── bill_type_repository_port.rs
│   │
│   └── iot/
│       ├── commands/
│       │   ├── register_device.rs
│       │   ├── assign_device_to_user.rs
│       │   ├── ingest_readings.rs
│       │   └── complete_session.rs
│       ├── queries/
│       │   ├── get_device.rs
│       │   ├── list_devices.rs
│       │   ├── get_device_readings.rs
│       │   ├── get_hourly_aggregates.rs
│       │   ├── get_daily_aggregates.rs
│       │   └── get_usage_by_user.rs
│       └── ports/
│           ├── iot_device_repository_port.rs
│           └── iot_reading_repository_port.rs
│
├── infrastructure/            # 🔵 IMPLEMENTATIONS - Adapters
│   ├── persistence/
│   │   ├── postgres/
│   │   │   ├── repositories/
│   │   │   │   ├── household_repository_impl.rs
│   │   │   │   ├── user_repository_impl.rs
│   │   │   │   ├── bill_repository_impl.rs
│   │   │   │   ├── bill_type_repository_impl.rs
│   │   │   │   ├── bill_item_repository_impl.rs
│   │   │   │   └── iot_device_repository_impl.rs
│   │   │   ├── migrations/
│   │   │   ├── mappers/
│   │   │   └── connection.rs
│   │   │
│   │   ├── timescaledb/
│   │   │   ├── repositories/
│   │   │   │   ├── iot_reading_repository_impl.rs
│   │   │   │   └── iot_aggregate_repository_impl.rs
│   │   │   ├── mappers/
│   │   │   └── connection.rs
│   │   │
│   │   └── redis/
│   │       ├── cache_repository.rs
│   │       ├── session_repository.rs
│   │       ├── rate_limiter.rs
│   │       └── queue/
│   │           ├── ocr_queue.rs
│   │           └── telemetry_queue.rs
│   │
│   ├── external/
│   │   ├── ocr/
│   │   │   ├── tesseract_service.rs
│   │   │   ├── paddle_ocr_service.rs
│   │   │   └── api_ocr_service.rs
│   │   ├── mqtt/
│   │   │   ├── mqtt_broker.rs
│   │   │   └── telemetry_subscriber.rs
│   │   └── email/
│   │       └── notification_service.rs
│   │
│   └── auth/
│       ├── jwt_service.rs
│       ├── password_hasher.rs
│       └── token_store.rs
│
├── interface/                 # 🔴 DELIVERY - HTTP, CLI, WebSocket
│   ├── http/
│   │   ├── routes/
│   │   │   ├── auth_routes.rs
│   │   │   ├── household_routes.rs
│   │   │   ├── user_routes.rs
│   │   │   ├── bill_routes.rs
│   │   │   ├── bill_type_routes.rs
│   │   │   └── iot_routes.rs
│   │   ├── middleware/
│   │   │   ├── auth_middleware.rs
│   │   │   ├── rate_limit_middleware.rs
│   │   │   ├── validation_middleware.rs
│   │   │   └── error_handler.rs
│   │   ├── extractors/
│   │   │   └── auth_user.rs
│   │   └── dto/
│   │       ├── request/
│   │       └── response/
│   │
│   ├── websocket/
│   │   ├── iot_websocket.rs
│   │   └── notifications.rs
│   │
│   └── cli/
│       └── commands.rs
│
├── config/
│   ├── settings.rs
│   └── environment.rs
│
├── di/
│   └── container.rs           # Dependency injection setup
│
└── main.rs                    # Entry point
```

---

## Value Objects (Objetos de Valor)

### `Money` — `domain/common/value_objects/money.rs`

```rust
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Money {
    cents: i64, // Armazenado em centavos (BRL)
}

impl Money {
    pub const ZERO: Money = Money { cents: 0 };
    pub const ONE_REAL: Money = Money { cents: 100 };

    pub fn from_reais(reais: Decimal) -> Result<Self, DomainError> {
        let cents = (reais * Decimal::from(100)).round().to_i64()
            .ok_or(DomainError::InvalidMoneyValue)?;
        if cents < 0 {
            return Err(DomainError::NegativeMoneyNotAllowed);
        }
        Ok(Money { cents })
    }

    pub fn from_cents(cents: i64) -> Result<Self, DomainError> {
        if cents < 0 {
            return Err(DomainError::NegativeMoneyNotAllowed);
        }
        Ok(Money { cents })
    }

    pub fn to_reais(&self) -> Decimal {
        Decimal::from(self.cents) / Decimal::from(100)
    }

    pub fn cents(&self) -> i64 {
        self.cents
    }

    // Operações aritméticas seguras
    pub fn add(&self, other: Money) -> Result<Money, DomainError> {
        self.cents.checked_add(other.cents)
            .map(Money { cents })
            .ok_or(DomainError::MoneyOverflow)
    }

    pub fn sub(&self, other: Money) -> Result<Money, DomainError> {
        self.cents.checked_sub(other.cents)
            .map(Money { cents })
            .ok_or(DomainError::MoneyUnderflow)
    }

    pub fn mul(&self, factor: Decimal) -> Result<Money, DomainError> {
        let result = (Decimal::from(self.cents) * factor).round().to_i64()
            .ok_or(DomainError::MoneyOverflow)?;
        if result < 0 {
            return Err(DomainError::NegativeMoneyNotAllowed);
        }
        Ok(Money { cents: result })
    }

    pub fn div(&self, divisor: Decimal) -> Result<Money, DomainError> {
        if divisor == Decimal::ZERO {
            return Err(DomainError::DivisionByZero);
        }
        let result = (Decimal::from(self.cents) / divisor).round().to_i64()
            .ok_or(DomainError::MoneyOverflow)?;
        Ok(Money { cents: result })
    }

    // Split proporcional (usado em BillSplit)
    pub fn split_proportional(&self, weights: &[Weight]) -> Result<Vec<Money>, DomainError> {
        let total_weight: u32 = weights.iter().map(|w| w.value()).sum();
        if total_weight == 0 {
            return Err(DomainError::InvalidWeightSum);
        }

        weights.iter().map(|w| {
            let factor = Decimal::from(w.value()) / Decimal::from(total_weight);
            self.mul(factor)
        }).collect()
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "R$ {}", self.to_reais().to_string().replace('.', ","))
    }
}
```

### `Weight` — `domain/common/value_objects/weight.rs`

```rust
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Weight {
    value: u32, // 0-10000 (representa 0.00% a 100.00%)
}

impl Weight {
    pub const ZERO: Weight = Weight { value: 0 };
    pub const HUNDRED_PERCENT: Weight = Weight { value: 10000 };

    pub fn from_percentage(percentage: f64) -> Result<Self, DomainError> {
        if !(0.0..=100.0).contains(&percentage) {
            return Err(DomainError::InvalidWeightRange);
        }
        let value = (percentage * 100.0).round() as u32;
        Ok(Weight { value })
    }

    pub fn from_basis_points(bps: u32) -> Result<Self, DomainError> {
        if bps > 10000 {
            return Err(DomainError::WeightExceedsMaximum);
        }
        Ok(Weight { value: bps })
    }

    pub fn value(&self) -> u32 {
        self.value
    }

    pub fn as_percentage(&self) -> f64 {
        self.value as f64 / 100.0
    }

    pub fn as_decimal(&self) -> Decimal {
        Decimal::from(self.value) / Decimal::from(10000)
    }
}

impl fmt::Display for Weight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2}%", self.as_percentage())
    }
}
```

### `Period` — `domain/common/value_objects/period.rs`

```rust
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    start: NaiveDate,
    end: NaiveDate,
}

impl Period {
    pub fn new(start: NaiveDate, end: NaiveDate) -> Result<Self, DomainError> {
        if start > end {
            return Err(DomainError::InvalidPeriod);
        }
        Ok(Period { start, end })
    }

    pub fn start(&self) -> NaiveDate {
        self.start
    }

    pub fn end(&self) -> NaiveDate {
        self.end
    }

    pub fn contains(&self, date: NaiveDate) -> bool {
        date >= self.start && date <= self.end
    }

    pub fn overlaps(&self, other: &Period) -> bool {
        self.start <= other.end && other.start <= self.end
    }

    pub fn month_year(&self) -> (u32, i32) {
        (self.start.month(), self.start.year())
    }
}
```

---

## Entities (Entidades)

### `BillItem` — `domain/bill/entities/bill_item.rs`

```rust
use crate::domain::common::value_objects::{Money, ItemCategory};
use uuid::Uuid;

#[derive(Debug, Clone)]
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
        let total_price = unit_price.mul(quantity)?;
        
        Ok(BillItem {
            id: Uuid::new_v4(),
            bill_id,
            description,
            quantity,
            unit_price,
            total_price,
            category,
            metadata,
        })
    }

    // Getters
    pub fn id(&self) -> Uuid { self.id }
    pub fn bill_id(&self) -> Uuid { self.bill_id }
    pub fn description(&self) -> &str { &self.description }
    pub fn quantity(&self) -> Decimal { self.quantity }
    pub fn unit_price(&self) -> Money { self.unit_price }
    pub fn total_price(&self) -> Money { self.total_price }
    pub fn category(&self) -> Option<&ItemCategory> { self.category.as_ref() }
    pub fn metadata(&self) -> &serde_json::Value { &self.metadata }

    // Validação de consistência
    pub fn validate_consistency(&self) -> Result<(), DomainError> {
        let expected = self.unit_price.mul(self.quantity)?;
        if expected != self.total_price {
            return Err(DomainError::ItemPriceMismatch);
        }
        Ok(())
    }
}
```

### `BillSplit` — `domain/bill/entities/bill_split.rs`

```rust
use crate::domain::common::value_objects::{Money, Weight};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BillSplit {
    id: Uuid,
    bill_id: Uuid,
    user_id: Uuid,
    weight: Weight,
    amount_calculated: Money,
    is_custom: bool,
}

impl BillSplit {
    pub fn new(
        bill_id: Uuid,
        user_id: Uuid,
        weight: Weight,
        total_amount: Money,
        is_custom: bool,
    ) -> Result<Self, DomainError> {
        let amount_calculated = total_amount.mul(weight.as_decimal())?;
        
        Ok(BillSplit {
            id: Uuid::new_v4(),
            bill_id,
            user_id,
            weight,
            amount_calculated,
            is_custom,
        })
    }

    pub fn recalculate(&mut self, total_amount: Money) -> Result<(), DomainError> {
        self.amount_calculated = total_amount.mul(self.weight.as_decimal())?;
        Ok(())
    }

    // Getters
    pub fn id(&self) -> Uuid { self.id }
    pub fn bill_id(&self) -> Uuid { self.bill_id }
    pub fn user_id(&self) -> Uuid { self.user_id }
    pub fn weight(&self) -> Weight { self.weight }
    pub fn amount_calculated(&self) -> Money { self.amount_calculated }
    pub fn is_custom(&self) -> bool { self.is_custom }
}
```

---

## Aggregates (Agregados)

### `Bill` — `domain/bill/aggregates/bill.rs` (Aggregate Root)

```rust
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
    
    // Domain events (não persistidos)
    events: Vec<Box<dyn DomainEvent>>,
}

impl Bill {
    // Factory: Criar nova conta em rascunho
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
        // Validações de negócio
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
        
        bill.add_event(Box::new(BillCreated {
            bill_id: bill.id,
            household_id,
            total_amount,
            created_by,
        }));
        
        Ok(bill)
    }

    // Factory: Reconstruir do banco (já confirmado/quitado)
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
            events: vec![],
        }
    }

    // Transição: Draft → Confirmed
    pub fn confirm(&mut self) -> Result<(), DomainError> {
        match self.status {
            BillStatus::Draft => {
                self.status = BillStatus::Confirmed;
                self.confirmed_at = Some(Utc::now());
                self.add_event(Box::new(BillConfirmed {
                    bill_id: self.id,
                    household_id: self.household_id,
                }));
                Ok(())
            }
            BillStatus::Confirmed => Err(DomainError::BillAlreadyConfirmed),
            BillStatus::Settled => Err(DomainError::BillAlreadySettled),
        }
    }

    // Transição: Confirmed → Settled
    pub fn settle(&mut self) -> Result<(), DomainError> {
        match self.status {
            BillStatus::Confirmed => {
                self.status = BillStatus::Settled;
                self.settled_at = Some(Utc::now());
                self.add_event(Box::new(BillSettled {
                    bill_id: self.id,
                    household_id: self.household_id,
                }));
                Ok(())
            }
            BillStatus::Draft => Err(DomainError::BillNotConfirmed),
            BillStatus::Settled => Err(DomainError::BillAlreadySettled),
        }
    }

    // Recalcular splits (admin alterou pesos)
    pub fn recalculate_splits(&mut self, new_splits: Vec<BillSplit>) -> Result<(), DomainError> {
        Self::validate_splits(&new_splits, self.total_amount)?;
        self.splits = new_splits;
        self.add_event(Box::new(BillSplitRecalculated {
            bill_id: self.id,
            household_id: self.household_id,
        }));
        Ok(())
    }

    // Validações privadas
    fn validate_splits(splits: &[BillSplit], total: Money) -> Result<(), DomainError> {
        let total_weight: u32 = splits.iter().map(|s| s.weight().value()).sum();
        if total_weight != 10000 {
            return Err(DomainError::InvalidWeightSum);
        }
        // Verificar se amounts batem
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

    // Event handling
    fn add_event(&mut self, event: Box<dyn DomainEvent>) {
        self.events.push(event);
    }

    pub fn take_events(&mut self) -> Vec<Box<dyn DomainEvent>> {
        std::mem::take(&mut self.events)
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

### `User` — `domain/user/aggregates/user.rs`

```rust
use crate::domain::common::value_objects::{Email, Weight};
use crate::domain::common::events::{UserInvited, UserWeightChanged};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct User {
    id: Uuid,
    household_id: Uuid,
    name: String,
    email: Email,
    password_hash: String,
    role: UserRole,
    weight_default: Weight,
    avatar_url: Option<String>,
    created_at: DateTime<Utc>,
    events: Vec<Box<dyn DomainEvent>>,
}

impl User {
    pub fn invite(
        household_id: Uuid,
        name: String,
        email: Email,
        password_hash: String,
        role: UserRole,
        weight_default: Weight,
        invited_by: Uuid,
    ) -> Result<Self, DomainError> {
        let user = User {
            id: Uuid::new_v4(),
            household_id,
            name,
            email,
            password_hash,
            role,
            weight_default,
            avatar_url: None,
            created_at: Utc::now(),
            events: vec![],
        };
        
        user.add_event(Box::new(UserInvited {
            user_id: user.id,
            household_id,
            invited_by,
        }));
        
        Ok(user)
    }

    pub fn update_weight(&mut self, new_weight: Weight, changed_by: Uuid) -> Result<(), DomainError> {
        if self.weight_default == new_weight {
            return Ok(()); // No change
        }
        self.weight_default = new_weight;
        self.add_event(Box::new(UserWeightChanged {
            user_id: self.id,
            household_id: self.household_id,
            old_weight: self.weight_default,
            new_weight,
            changed_by,
        }));
        Ok(())
    }

    pub fn change_role(&mut self, new_role: UserRole, changed_by: Uuid) -> Result<(), DomainError> {
        if self.role == new_role {
            return Ok(());
        }
        // Não permitir remover último admin
        if self.role == UserRole::Admin && new_role != UserRole::Admin {
            // Verificação seria no domain service
        }
        self.role = new_role;
        Ok(())
    }

    // Getters + events...
}
```

### `IoTDevice` — `domain/iot/aggregates/iot_device.rs`

```rust
use crate::domain::iot::value_objects::{DeviceType, DeviceLocation, SessionId};
use crate::domain::common::events::{DeviceRegistered, ReadingsReceived, SessionCompleted};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct IoTDevice {
    id: Uuid,
    household_id: Uuid,
    device_type: DeviceType,
    location: DeviceLocation,
    user_id: Option<Uuid>, // Assigned person
    config: serde_json::Value,
    current_session: Option<SessionId>,
    created_at: DateTime<Utc>,
    events: Vec<Box<dyn DomainEvent>>,
}

impl IoTDevice {
    pub fn register(
        household_id: Uuid,
        device_type: DeviceType,
        location: DeviceLocation,
        config: serde_json::Value,
    ) -> Result<Self, DomainError> {
        let device = IoTDevice {
            id: Uuid::new_v4(),
            household_id,
            device_type,
            location,
            user_id: None,
            config,
            current_session: None,
            created_at: Utc::now(),
            events: vec![],
        };
        
        device.add_event(Box::new(DeviceRegistered {
            device_id: device.id,
            household_id,
            device_type: device.device_type,
        }));
        
        Ok(device)
    }

    pub fn assign_to_user(&mut self, user_id: Uuid) -> Result<(), DomainError> {
        self.user_id = Some(user_id);
        Ok(())
    }

    pub fn start_session(&mut self) -> SessionId {
        let session_id = SessionId::new();
        self.current_session = Some(session_id);
        session_id
    }

    pub fn end_session(&mut self) -> Option<SessionId> {
        let session = self.current_session.take();
        if let Some(s) = session {
            self.add_event(Box::new(SessionCompleted {
                device_id: self.id,
                session_id: s,
            }));
        }
        session
    }

    pub fn record_readings(&mut self, readings: Vec<IoTReading>) -> Result<(), DomainError> {
        // Validar readings pertencem a este device
        for r in &readings {
            if r.device_id() != self.id {
                return Err(DomainError::ReadingDeviceMismatch);
            }
        }
        self.add_event(Box::new(ReadingsReceived {
            device_id: self.id,
            reading_count: readings.len(),
            session_id: self.current_session,
        }));
        Ok(())
    }
}
```

---

## Domain Services (Serviços de Domínio)

### `SplitCalculator` — `domain/bill/services/split_calculator.rs`

```rust
use crate::domain::bill::aggregates::Bill;
use crate::domain::bill::entities::BillSplit;
use crate::domain::common::value_objects::{Money, Weight};
use crate::domain::user::aggregates::User;

pub struct SplitCalculator;

impl SplitCalculator {
    /// Calcula splits baseados nos pesos default dos usuários
    pub fn calculate_from_defaults(
        total: Money,
        users: &[User],
    ) -> Result<Vec<BillSplit>, DomainError> {
        let weights: Vec<Weight> = users.iter().map(|u| u.weight_default()).collect();
        let amounts = total.split_proportional(&weights)?;
        
        users.iter().zip(amounts).zip(weights)
            .map(|((user, amount), weight)| BillSplit::new(
                Uuid::nil(), // bill_id preenchido depois
                user.id(),
                weight,
                total,
                false, // is_custom = false
            ).map(|mut split| {
                split.amount_calculated = amount;
                split
            }))
            .collect()
    }

    /// Recalcula splits mantendo pesos customizados
    pub fn recalculate_with_custom_weights(
        total: Money,
        existing_splits: &[BillSplit],
    ) -> Result<Vec<BillSplit>, DomainError> {
        existing_splits.iter().map(|split| {
            let mut new_split = split.clone();
            new_split.recalculate(total)?;
            Ok(new_split)
        }).collect()
    }

    /// Ajusta pesos baseado em uso medido (IoT)
    pub fn adjust_by_usage(
        total: Money,
        base_splits: &[BillSplit],
        usage_factors: &HashMap<Uuid, f64>, // user_id -> factor (0.0-2.0)
    ) -> Result<Vec<BillSplit>, DomainError> {
        // Fórmula: novo_peso = peso_base * fator_uso / soma(peso_base * fator_uso)
        let mut adjusted: Vec<(Uuid, Weight)> = Vec::new();
        
        for split in base_splits {
            let factor = usage_factors.get(&split.user_id()).copied().unwrap_or(1.0);
            let base_bps = split.weight().value() as f64;
            let adjusted_bps = (base_bps * factor).round() as u32;
            adjusted.push((split.user_id(), Weight::from_basis_points(adjusted_bps)?));
        }
        
        // Normalizar para somar 10000
        let total_bps: u32 = adjusted.iter().map(|(_, w)| w.value()).sum();
        if total_bps == 0 {
            return Err(DomainError::InvalidWeightSum);
        }
        
        let normalized: Vec<BillSplit> = adjusted.into_iter()
            .map(|(user_id, weight)| {
                let normalized_bps = (weight.value() as f64 * 10000.0 / total_bps as f64).round() as u32;
                let normalized_weight = Weight::from_basis_points(normalized_bps).unwrap();
                BillSplit::new(Uuid::nil(), user_id, normalized_weight, total, true)
            })
            .collect::<Result<Vec<_>, _>>()?;
        
        Ok(normalized)
    }
}
```

### `UsageAnalyzer` — `domain/iot/services/usage_analyzer.rs`

```rust
use crate::domain::iot::aggregates::IoTDevice;
use crate::domain::iot::entities::IoTReading;
use crate::domain::common::value_objects::Period;
use std::collections::HashMap;

pub struct UsageAnalyzer;

impl UsageAnalyzer {
    /// Calcula fator de uso por usuário baseado em leituras de chuveiro
    pub fn calculate_shower_usage_factors(
        readings: &[IoTReading],
        devices: &[IoTDevice],
        period: &Period,
        users: &[User], // 필요: lista de usuários da casa
    ) -> HashMap<Uuid, f64> {
        // Agrupar leituras por device → user
        let mut user_flow_ml: HashMap<Uuid, f64> = HashMap::new();
        
        for device in devices {
            if let Some(user_id) = device.user_id() {
                if device.device_type() == DeviceType::Shower {
                    let device_readings: Vec<_> = readings.iter()
                        .filter(|r| r.device_id() == device.id() && period.contains(r.timestamp().date()))
                        .collect();
                    
                    let total_flow: f64 = device_readings.iter()
                        .filter_map(|r| r.flow_ml())
                        .sum();
                    
                    *user_flow_ml.entry(user_id).or_insert(0.0) += total_flow;
                }
            }
        }
        
        // Calcular fatores normalizados (média = 1.0)
        let total_flow: f64 = user_flow_ml.values().sum();
        let user_count = users.len() as f64;
        let avg_flow = if user_count > 0.0 { total_flow / user_count } else { 0.0 };
        
        let mut factors = HashMap::new();
        for user in users {
            let flow = user_flow_ml.get(&user.id()).copied().unwrap_or(0.0);
            let factor = if avg_flow > 0.0 { flow / avg_flow } else { 1.0 };
            // Clamp entre 0.1 e 2.0 para evitar extremos
            factors.insert(user.id(), factor.clamp(0.1, 2.0));
        }
        
        factors
    }

    /// Calcula ocupação de áreas comuns
    pub fn calculate_area_occupancy(
        readings: &[IoTReading],
        devices: &[IoTDevice],
        period: &Period,
    ) -> HashMap<String, f64> { // location -> hours occupied
        let mut occupancy = HashMap::new();
        
        for device in devices {
            if device.device_type() == DeviceType::Area {
                let device_readings: Vec<_> = readings.iter()
                    .filter(|r| r.device_id() == device.id() && period.contains(r.timestamp().date()))
                    .collect();
                
                let presence_minutes: i64 = device_readings.iter()
                    .filter(|r| r.presence().unwrap_or(false))
                    .count() as i64; // assumindo 1 reading/min
                
                occupancy.insert(device.location().to_string(), presence_minutes as f64 / 60.0);
            }
        }
        
        occupancy
    }
}
```

---

## Use Cases (Casos de Uso / Application Services)

### `CreateBillUseCase` — `application/bill/commands/create_bill.rs`

```rust
use crate::application::common::interfaces::{UnitOfWork, EventPublisher, OcrService};
use crate::domain::bill::aggregates::Bill;
use crate::domain::bill::repositories::{BillRepository, BillTypeRepository};
use crate::domain::user::repositories::UserRepository;

#[derive(Debug, Clone)]
pub struct CreateBillCommand {
    pub household_id: Uuid,
    pub bill_type_id: Uuid,
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub total_amount: Money,
    pub notes: Option<String>,
    pub items: Vec<CreateBillItemCommand>,
    pub created_by: Uuid,
}

#[derive(Debug, Clone)]
pub struct CreateBillItemCommand {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Money,
    pub category: Option<String>,
    pub metadata: serde_json::Value,
}

pub struct CreateBillUseCase<U: UnitOfWork> {
    uow: U,
    bill_repo: BillRepository,
    bill_type_repo: BillTypeRepository,
    user_repo: UserRepository,
    event_publisher: EventPublisher,
    ocr_service: Option<Box<dyn OcrService>>,
}

impl<U: UnitOfWork> CreateBillUseCase<U> {
    pub async fn execute(&self, cmd: CreateBillCommand) -> Result<Bill, ApplicationError> {
        // 1. Validar bill_type existe e pertence à household
        let bill_type = self.bill_type_repo.find_by_id(cmd.bill_type_id).await?
            .ok_or(ApplicationError::BillTypeNotFound)?;
        if bill_type.household_id() != cmd.household_id {
            return Err(ApplicationError::BillTypeMismatch);
        }

        // 2. Buscar usuários da household para calcular splits default
        let users = self.user_repo.list_by_household(cmd.household_id).await?;

        // 3. Criar BillItems
        let items: Result<Vec<BillItem>, _> = cmd.items.into_iter().map(|item_cmd| {
            BillItem::new(
                Uuid::nil(), // bill_id preenchido pelo aggregate
                item_cmd.description,
                item_cmd.quantity,
                item_cmd.unit_price,
                item_cmd.category.map(ItemCategory::new),
                item_cmd.metadata,
            )
        }).collect();
        let items = items?;

        // 4. Calcular splits (usar pesos default dos usuários)
        let splits = SplitCalculator::calculate_from_defaults(cmd.total_amount, &users)?;

        // 5. Criar aggregate Bill
        let period = Period::new(cmd.period_start, cmd.period_end)?;
        let mut bill = Bill::create_draft(
            cmd.household_id,
            cmd.bill_type_id,
            period,
            cmd.total_amount,
            cmd.notes,
            cmd.created_by,
            items,
            splits,
        )?;

        // 6. Persistir (UoW garante atomicidade)
        async with self.uow.begin() {
            self.bill_repo.save(&bill).await?;
            // Items e splits salvos via cascade ou repositórios separados
        }.await?;

        // 7. Publicar eventos
        for event in bill.take_events() {
            self.event_publisher.publish(event).await?;
        }

        Ok(bill)
    }
}
```

### `IngestIoTReadingsUseCase` — `application/iot/commands/ingest_readings.rs`

```rust
#[derive(Debug, Clone)]
pub struct IngestReadingsCommand {
    pub device_id: Uuid,
    pub readings: Vec<CreateIoTReadingCommand>,
}

#[derive(Debug, Clone)]
pub struct CreateIoTReadingCommand {
    pub ts: DateTime<Utc>,
    pub flow_ml: Option<Decimal>,
    pub duration_sec: Option<i32>,
    pub temp_c: Option<Decimal>,
    pub presence: Option<bool>,
    pub session_id: Option<Uuid>,
    pub metadata: serde_json::Value,
}

pub struct IngestIoTReadingsUseCase<U: UnitOfWork> {
    uow: U,
    device_repo: IoTDeviceRepository,
    reading_repo: IoTReadingRepository,
    event_publisher: EventPublisher,
}

impl<U: UnitOfWork> IngestIoTReadingsUseCase<U> {
    pub async fn execute(&self, cmd: IngestReadingsCommand) -> Result<(), ApplicationError> {
        // 1. Validar device existe
        let mut device = self.device_repo.find_by_id(cmd.device_id).await?
            .ok_or(ApplicationError::DeviceNotFound)?;

        // 2. Converter para domain entities
        let readings: Result<Vec<IoTReading>, _> = cmd.readings.into_iter().map(|r| {
            IoTReading::new(
                cmd.device_id,
                r.ts,
                r.flow_ml,
                r.duration_sec,
                r.temp_c,
                r.presence,
                r.session_id,
                r.metadata,
            )
        }).collect();
        let readings = readings?;

        // 3. Device registra leituras (validação de sessão, etc)
        device.record_readings(readings.clone())?;

        // 4. Persistir (batch insert para performance)
        async with self.uow.begin() {
            self.reading_repo.save_batch(&readings).await?;
            self.device_repo.save(&device).await?;
        }.await?;

        // 5. Publicar eventos
        for event in device.take_events() {
            self.event_publisher.publish(event).await?;
        }

        Ok(())
    }
}
```

### `GetMonthlyBalancesQuery` — `application/bill/queries/get_monthly_balances.rs`

```rust
#[derive(Debug, Clone)]
pub struct GetMonthlyBalancesQuery {
    pub household_id: Uuid,
    pub month: NaiveDate, // primeiro dia do mês
}

#[derive(Debug, Clone)]
pub struct UserBalanceDto {
    pub user_id: Uuid,
    pub user_name: String,
    pub total_owed: Money,
    pub total_paid: Money,
    pub net_balance: Money, // positivo = deve receber, negativo = deve pagar
}

pub struct GetMonthlyBalancesUseCase {
    bill_repo: BillRepository,
    user_repo: UserRepository,
    cache: CacheRepository,
}

impl GetMonthlyBalancesUseCase {
    pub async fn execute(&self, query: GetMonthlyBalancesQuery) -> Result<Vec<UserBalanceDto>, ApplicationError> {
        // Tentar cache primeiro
        let cache_key = format!("balances:{}:{}", query.household_id, query.month.format("%Y-%m"));
        if let Some(cached) = self.cache.get(&cache_key).await? {
            return Ok(cached);
        }

        // Buscar via view SQL otimizada (v_monthly_balances)
        let balances = self.bill_repo.get_monthly_balances(query.household_id, query.month).await?;

        // Cache por 60s
        self.cache.set(&cache_key, &balances, Duration::seconds(60)).await?;

        Ok(balances)
    }
}
```

---

## Repository Ports (Interfaces)

### `BillRepository` — `domain/bill/repositories/bill_repository.rs`

```rust
use crate::domain::bill::aggregates::Bill;
use crate::domain::bill::entities::{BillItem, BillSplit};

#[async_trait]
pub trait BillRepository: Send + Sync {
    async fn save(&self, bill: &Bill) -> Result<(), DomainError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Bill>, DomainError>;
    async fn find_by_id_with_relations(&self, id: Uuid) -> Result<Option<BillWithRelations>, DomainError>;
    async fn list(&self, filter: BillFilter) -> Result<Vec<Bill>, DomainError>;
    async fn get_monthly_balances(&self, household_id: Uuid, month: NaiveDate) -> Result<Vec<UserBalanceDto>, DomainError>;
    async fn get_spending_by_category(&self, household_id: Uuid, month: NaiveDate) -> Result<Vec<CategorySpendingDto>, DomainError>;
}

pub struct BillFilter {
    pub household_id: Uuid,
    pub bill_type_id: Option<Uuid>,
    pub status: Option<BillStatus>,
    pub period_start: Option<NaiveDate>,
    pub period_end: Option<NaiveDate>,
    pub cursor: Option<Uuid>, // cursor-based pagination
    pub limit: u32,
}
```

### `IoTReadingRepository` — `domain/iot/repositories/iot_reading_repository.rs`

```rust
use crate::domain::iot::entities::IoTReading;
use crate::domain::iot::aggregates::IoTReadingHourly;

#[async_trait]
pub trait IoTReadingRepository: Send + Sync {
    async fn save_batch(&self, readings: &[IoTReading]) -> Result<(), DomainError>;
    async fn find_by_device(&self, device_id: Uuid, period: Period, limit: u32) -> Result<Vec<IoTReading>, DomainError>;
    async fn find_by_session(&self, session_id: Uuid) -> Result<Vec<IoTReading>, DomainError>;
    async fn get_hourly_aggregates(&self, device_id: Uuid, period: Period) -> Result<Vec<IoTReadingHourly>, DomainError>;
    async fn get_daily_aggregates(&self, device_id: Uuid, period: Period) -> Result<Vec<IoTReadingDaily>, DomainError>;
    async fn get_usage_by_user(&self, household_id: Uuid, period: Period) -> Result<HashMap<Uuid, f64>, DomainError>;
}
```

---

## Domain Events

```rust
// domain/common/events/domain_event.rs
pub trait DomainEvent: Send + Sync + std::fmt::Debug {
    fn event_type(&self) -> &'static str;
    fn occurred_at(&self) -> DateTime<Utc>;
    fn aggregate_id(&self) -> Uuid;
}

// domain/bill/events/bill_events.rs
#[derive(Debug, Clone, Serialize)]
pub struct BillCreated {
    pub bill_id: Uuid,
    pub household_id: Uuid,
    pub total_amount: Money,
    pub created_by: Uuid,
    pub occurred_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillConfirmed {
    pub bill_id: Uuid,
    pub household_id: Uuid,
    pub occurred_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillSettled {
    pub bill_id: Uuid,
    pub household_id: Uuid,
    pub occurred_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillSplitRecalculated {
    pub bill_id: Uuid,
    pub household_id: Uuid,
    pub occurred_at: DateTime<Utc>,
}
```

---

## Dependency Injection (Container)

```rust
// di/container.rs
use crate::application::bill::commands::CreateBillUseCase;
use crate::application::bill::queries::GetMonthlyBalancesUseCase;
use crate::application::iot::commands::IngestIoTReadingsUseCase;
use crate::infrastructure::persistence::postgres::repositories::*;
use crate::infrastructure::persistence::timescaledb::repositories::*;
use crate::infrastructure::persistence::redis::*;
use crate::infrastructure::external::ocr::*;
use crate::infrastructure::auth::*;

pub struct Container {
    pub create_bill_use_case: CreateBillUseCase<PostgresUnitOfWork>,
    pub get_monthly_balances_use_case: GetMonthlyBalancesUseCase,
    pub ingest_iot_readings_use_case: IngestIoTReadingsUseCase<PostgresUnitOfWork>,
    // ... outros use cases
}

impl Container {
    pub fn new(config: &Config) -> Self {
        // Connections
        let pg_pool = PgPool::connect(&config.database_url_primary).await.unwrap();
        let ts_pool = PgPool::connect(&config.database_url_telemetry).await.unwrap();
        let redis_client = redis::Client::open(config.redis_url).unwrap();

        // Repositories
        let bill_repo = PostgresBillRepository::new(pg_pool.clone());
        let bill_type_repo = PostgresBillTypeRepository::new(pg_pool.clone());
        let user_repo = PostgresUserRepository::new(pg_pool.clone());
        let household_repo = PostgresHouseholdRepository::new(pg_pool.clone());
        let iot_device_repo = PostgresIoTDeviceRepository::new(pg_pool.clone());
        let iot_reading_repo = TimescaleIoTReadingRepository::new(ts_pool.clone());
        let iot_aggregate_repo = TimescaleIoTAggregateRepository::new(ts_pool);

        // Infrastructure services
        let cache = RedisCacheRepository::new(redis_client.clone());
        let session_store = RedisSessionRepository::new(redis_client.clone());
        let rate_limiter = RedisRateLimiter::new(redis_client.clone());
        let ocr_queue = RedisOcrQueue::new(redis_client.clone());
        let telemetry_queue = RedisTelemetryQueue::new(redis_client);

        // OCR Service (escolher implementação)
        let ocr_service: Box<dyn OcrService> = if config.ocr_provider == "tesseract" {
            Box::new(TesseractOcrService::new())
        } else {
            Box::new(ApiOcrService::new(config.ocr_api_key.clone()))
        };

        // Unit of Work
        let uow = PostgresUnitOfWork::new(pg_pool);

        // Event Publisher
        let event_publisher = KafkaEventPublisher::new(config.kafka_brokers.clone());

        // Auth
        let jwt_service = JwtService::new(config.jwt_secret.clone());
        let password_hasher = Argon2PasswordHasher::new();

        // Use Cases
        let create_bill_use_case = CreateBillUseCase::new(
            uow.clone(),
            bill_repo,
            bill_type_repo,
            user_repo,
            event_publisher.clone(),
            Some(ocr_service),
        );

        let get_monthly_balances_use_case = GetMonthlyBalancesUseCase::new(
            bill_repo,
            user_repo,
            cache,
        );

        let ingest_iot_readings_use_case = IngestIoTReadingsUseCase::new(
            uow,
            iot_device_repo,
            iot_reading_repo,
            event_publisher,
        );

        Container {
            create_bill_use_case,
            get_monthly_balances_use_case,
            ingest_iot_readings_use_case,
        }
    }
}
```

---

## Regras de Arquitetura (Enforcement)

| Camada | Pode Importar | NÃO Pode Importar |
|--------|---------------|-------------------|
| **domain** | `std`, `serde`, `uuid`, `chrono`, `rust_decimal`, `thiserror` | `sqlx`, `axum`, `redis`, `reqwest`, `tokio`, `tracing` |
| **application** | `domain`, `std`, `async-trait`, `thiserror` | `sqlx`, `axum`, `redis`, implementações concretas |
| **infrastructure** | `domain`, `application` (ports), `sqlx`, `redis`, `reqwest`, `tracing` | `axum` (exceto middleware auth) |
| **interface** | `application` (use cases), `axum`, `serde_json`, `validator` | `sqlx`, `redis`, domain entities diretamente |

**Validação no CI**:
```bash
# Cargo deny para banir imports proibidos no domain
cargo deny check --deny-direct-dependencies sqlx axum redis reqwest tokio tracing
```

---

## Testes por Camada

| Camada | Estratégia |
|--------|------------|
| **Domain** | Unit tests puros (sem mocks) - testar invariantes, value objects, aggregate behavior |
| **Application** | Unit tests com mocks dos ports (repository, services) - testar orquestração |
| **Infrastructure** | Integration tests com testcontainers (PostgreSQL, TimescaleDB, Redis reais) |
| **Interface** | Contract tests (HTTP), E2E com Testcontainers full stack |

---

## Próximos Passos de Implementação

1. **Criar estrutura de pastas** conforme acima
2. **Implementar Value Objects** (Money, Weight, Period, Email)
3. **Implementar Domain Events** + Event Publisher trait
4. **Implementar Aggregates** (Bill, User, IoTDevice) com factory methods
5. **Implementar Domain Services** (SplitCalculator, UsageAnalyzer)
5. **Definir Repository Traits** no domain
6. **Implementar Use Cases** no application
7. **Implementar Repositories** no infrastructure (PostgreSQL + TimescaleDB)
8. **Configurar DI Container**
9. **Criar HTTP Routes** chamando Use Cases