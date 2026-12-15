# Billing Module — Domain Design

> Domain model for the Billing bounded context following Dividex patterns (Clean Architecture, DDD, TDD).

---

## Business Context

The Billing module handles **household expense management** with support for:
- **OCR processing** of fiscal documents (notas fiscais, receipts)
- **Multiple bill types**: Utilities (water, electricity, piped gas), Market receipts (item-level splits), Fuel, Provisions, Taxes (IPTU)
- **Flexible splitting**: Equal, proportional (weights), per-item, custom
- **Audit trail**: Blame/attribution for every cost insertion (who, when, source)
- **Bill lifecycle**: Draft → Confirmed → Settled

---

## Ubiquitous Language (Billing Context)

| Term | Definition | Context Notes |
|------|-----------|---------------|
| **Bill** | A single expense record for a period (e.g., "Jan 2025 Water Bill", "Market receipt #123") | Aggregate root |
| **Bill Type** | Template defining category, default split method, recurrence for recurring bills | Aggregate root |
| **Bill Item** | Line item within a bill (description, qty, unit price, category) | Entity, can be split individually |
| **Bill Split** | Portion of bill/item assigned to a member (weight + calculated amount) | Entity |
| **Split Method** | How splits are calculated: `Equal`, `Proportional` (weights), `PerItem`, `Custom` | Value Object |
| **Bill Category** | `UtilityWater`, `UtilityElectricity`, `UtilityPipedGas`, `Market`, `Fuel`, `Provisions`, `TaxIPTU`, `TaxOther`, `GasCanister`, `Other` | Value Object |
| **OCR Result** | Parsed data from fiscal document (items, totals, dates, merchant) | Value Object |
| **Blame Info** | Attribution: `inserted_by` (MemberId), `inserted_at`, `source` (Manual/OCR), `ocr_metadata` | Value Object |
| **Bill Status** | `Draft` (editable), `Confirmed` (locked splits), `Settled` (paid) | Value Object |
| **Period** | Billing month [start, end] — reused from common | Value Object |
| **Money** | BRL cents — reused from common | Value Object |
| **Weight** | Basis points 0–10,000 — reused from common | Value Object |

---

## Value Objects

### BillCategory
```rust
// domain/billing/value_objects/bill_category.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum BillCategory {
    UtilityWater,
    UtilityElectricity,
    UtilityPipedGas,
    Market,           // Supermarket receipts (item-level split)
    Fuel,             // Fuel receipts
    Provisions,       // General provisions/supplies
    TaxIPTU,          // Property tax
    TaxOther,         // Other taxes
    GasCanister,      // Botijão de gás (unit product)
    Other,
}

impl BillCategory {
    pub fn is_utility(&self) -> bool {
        matches!(self, Self::UtilityWater | Self::UtilityElectricity | Self::UtilityPipedGas)
    }

    pub fn is_item_splittable(&self) -> bool {
        matches!(self, Self::Market | Self::Provisions)
    }

    pub fn default_split_method(&self) -> SplitMethod {
        match self {
            Self::UtilityWater | Self::UtilityElectricity | Self::UtilityPipedGas => SplitMethod::Proportional,
            Self::Market | Self::Provisions => SplitMethod::PerItem,
            Self::Fuel => SplitMethod::Proportional,
            Self::TaxIPTU | Self::TaxOther => SplitMethod::Equal,
            Self::GasCanister => SplitMethod::Equal,
            Self::Other => SplitMethod::Proportional,
        }
    }
}
```

### SplitMethod
```rust
// domain/billing/value_objects/split_method.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum SplitMethod {
    Equal,              // Divide equally among members
    Proportional,       // Use member default weights
    PerItem,            // Each item split independently (market receipts)
    Custom,             // Manual override per bill
}
```

### BlameInfo
```rust
// domain/billing/value_objects/blame_info.rs
use uuid::Uuid;
use time::OffsetDateTime;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlameInfo {
    inserted_by: Uuid,           // MemberId who created this
    inserted_at: OffsetDateTime,
    source: InsertionSource,
    ocr_metadata: Option<OcrMetadata>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InsertionSource {
    Manual,
    OCR,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrMetadata {
    provider: String,            // "tesseract", "paddleocr", "api"
    confidence: f32,             // 0.0-1.0
    raw_text: Option<String>,    // Full OCR text (optional, for debugging)
    document_type: Option<String>, // "nota_fiscal", "receipt", "invoice"
}

impl BlameInfo {
    pub fn new_manual(inserted_by: Uuid) -> Self {
        Self {
            inserted_by,
            inserted_at: OffsetDateTime::now_utc(),
            source: InsertionSource::Manual,
            ocr_metadata: None,
        }
    }

    pub fn new_ocr(inserted_by: Uuid, metadata: OcrMetadata) -> Self {
        Self {
            inserted_by,
            inserted_at: OffsetDateTime::now_utc(),
            source: InsertionSource::OCR,
            ocr_metadata: Some(metadata),
        }
    }

    // Getters...
}
```

### OCRResult
```rust
// domain/billing/value_objects/ocr_result.rs
use crate::domain::common::value_objects::Money;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrResult {
    pub document_number: Option<String>,     // Nota fiscal number
    pub merchant_name: Option<String>,       // Store/utility name
    pub issue_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub total_amount: Money,
    pub items: Vec<OcrItem>,
    pub category_hint: Option<BillCategory>, // Detected from merchant/keywords
    pub confidence: f32,                     // Overall confidence
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrItem {
    pub description: String,
    pub quantity: Option<Decimal>,
    pub unit_price: Option<Money>,
    pub total_price: Money,
    pub category_hint: Option<ItemCategory>,
}
```

### BillStatus
```rust
// domain/billing/value_objects/bill_status.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum BillStatus {
    Draft,      // Editable, splits can change
    Confirmed,  // Splits locked, ready for payment
    Settled,    // Fully paid
}

impl BillStatus {
    pub fn can_transition_to(&self, new: BillStatus) -> bool {
        match (self, new) {
            (BillStatus::Draft, BillStatus::Confirmed) => true,
            (BillStatus::Confirmed, BillStatus::Settled) => true,
            _ => false,
        }
    }
}
```

### ItemCategory
```rust
// domain/billing/value_objects/item_category.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ItemCategory {
    Food,
    Beverage,
    Cleaning,
    Hygiene,
    Fuel,
    Medicine,
    Pet,
    Baby,
    Other,
}
```

---

## Entities

### BillItem (Item-Level Splitting Support)
```rust
// domain/billing/entities/bill_item.rs
use crate::domain::billing::value_objects::{Money, ItemCategory, SplitMethod};
use crate::domain::billing::entities::BillItemSplit;
use uuid::Uuid;
use rust_decimal::Decimal;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillItem {
    id: Uuid,
    bill_id: Uuid,
    description: String,
    quantity: Decimal,
    unit_price: Money,
    total_price: Money,
    category: Option<ItemCategory>,
    split_method: SplitMethod,       // How THIS item is split (override bill default)
    splits: Vec<BillItemSplit>,      // Per-item splits (for PerItem method)
    metadata: serde_json::Value,
    blame: BlameInfo,
}

impl BillItem {
    pub fn new(
        bill_id: Uuid,
        description: String,
        quantity: Decimal,
        unit_price: Money,
        category: Option<ItemCategory>,
        split_method: SplitMethod,
        metadata: serde_json::Value,
        blame: BlameInfo,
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
            split_method,
            splits: vec![],
            metadata,
            blame,
        })
    }

    // For PerItem split method: set custom splits for this item
    pub fn set_item_splits(&mut self, splits: Vec<BillItemSplit>) -> Result<(), DomainError> {
        if self.split_method != SplitMethod::PerItem {
            return Err(DomainError::InvalidSplitMethodForItem);
        }
        // Validate splits sum to total_price
        let sum: Money = splits.iter()
            .try_fold(Money::ZERO, |acc, s| acc.add(s.amount_calculated()))?;
        if sum != self.total_price {
            return Err(DomainError::ItemSplitAmountMismatch);
        }
        self.splits = splits;
        Ok(())
    }

    // Getters...
    pub fn id(&self) -> Uuid { self.id }
    pub fn total_price(&self) -> Money { self.total_price }
    pub fn split_method(&self) -> SplitMethod { self.split_method }
    pub fn splits(&self) -> &[BillItemSplit] { &self.splits }
    pub fn blame(&self) -> &BlameInfo { &self.blame }
}
```

### BillItemSplit (Per-Item Allocation)
```rust
// domain/billing/entities/bill_item_split.rs
use crate::domain::common::value_objects::{Money, Weight};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillItemSplit {
    id: Uuid,
    bill_item_id: Uuid,
    user_id: Uuid,
    weight: Weight,              // Basis points for this item
    amount_calculated: Money,
    is_custom: bool,             // True if overridden from default
}

impl BillItemSplit {
    pub fn new(
        bill_item_id: Uuid,
        user_id: Uuid,
        weight: Weight,
        total_amount: Money,
        is_custom: bool,
    ) -> Result<Self, DomainError> {
        let amount_calculated = total_amount.mul(weight.as_decimal())?;
        
        Ok(BillItemSplit {
            id: Uuid::new_v4(),
            bill_item_id,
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

    // Getters...
}
```

### BillSplit (Bill-Level Allocation)
```rust
// domain/billing/entities/bill_split.rs (enhanced from clean-architecture.md)
use crate::domain::common::value_objects::{Money, Weight};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillSplit {
    id: Uuid,
    bill_id: Uuid,
    user_id: Uuid,
    weight: Weight,
    amount_calculated: Money,
    is_custom: bool,
    blame: BlameInfo,            // Who set this split
}

impl BillSplit {
    pub fn new(
        bill_id: Uuid,
        user_id: Uuid,
        weight: Weight,
        total_amount: Money,
        is_custom: bool,
        blame: BlameInfo,
    ) -> Result<Self, DomainError> {
        let amount_calculated = total_amount.mul(weight.as_decimal())?;
        
        Ok(BillSplit {
            id: Uuid::new_v4(),
            bill_id,
            user_id,
            weight,
            amount_calculated,
            is_custom,
            blame,
        })
    }

    pub fn recalculate(&mut self, total_amount: Money, blame: BlameInfo) -> Result<(), DomainError> {
        self.amount_calculated = total_amount.mul(self.weight.as_decimal())?;
        self.blame = blame;
        Ok(())
    }

    // Getters...
}
```

---

## Aggregates

### BillType (Template for Recurring Bills)
```rust
// domain/billing/aggregates/bill_type.rs
use crate::domain::billing::value_objects::{BillCategory, SplitMethod};
use crate::domain::common::value_objects::Period;
use crate::domain::common::events::BillTypeCreated;
use uuid::Uuid;
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct BillType {
    id: Uuid,
    household_id: Uuid,
    name: String,
    category: BillCategory,
    default_split_method: SplitMethod,
    recurrence: Option<RecurrenceRule>,  // None = one-off
    default_items: Vec<BillTypeItem>,    // Template items
    is_active: bool,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    events: Vec<Box<dyn DomainEvent>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurrenceRule {
    pub frequency: RecurrenceFrequency,
    pub day_of_month: Option<u8>,      // For monthly: 1-28, or Last
    pub month_of_year: Option<u8>,     // For yearly
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecurrenceFrequency {
    Monthly,
    Quarterly,
    Yearly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillTypeItem {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Money,
    pub category: Option<ItemCategory>,
    pub split_method: SplitMethod,
}

impl BillType {
    pub fn create(
        household_id: Uuid,
        name: String,
        category: BillCategory,
        recurrence: Option<RecurrenceRule>,
        default_items: Vec<BillTypeItem>,
        created_by: Uuid,
    ) -> Result<Self, DomainError> {
        let bill_type = BillType {
            id: Uuid::new_v4(),
            household_id,
            name,
            category,
            default_split_method: category.default_split_method(),
            recurrence,
            default_items,
            is_active: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            events: vec![],
        };

        bill_type.add_event(Box::new(BillTypeCreated {
            bill_type_id: bill_type.id,
            household_id,
            category: bill_type.category,
            created_by,
        }));

        Ok(bill_type)
    }

    pub fn reconstruct(...) -> Self { ... }  // No events

    pub fn update_config(&mut self, name: String, category: BillCategory, recurrence: Option<RecurrenceRule>) {
        self.name = name;
        self.category = category;
        self.default_split_method = category.default_split_method();
        self.recurrence = recurrence;
        self.updated_at = Utc::now();
    }

    pub fn deactivate(&mut self) { self.is_active = false; }

    // Events + getters...
}
```

### Bill (Enhanced from clean-architecture.md)
```rust
// domain/billing/aggregates/bill.rs
use crate::domain::billing::entities::{BillItem, BillSplit, BillItemSplit};
use crate::domain::billing::value_objects::{BillStatus, BillCategory, SplitMethod, BlameInfo};
use crate::domain::common::value_objects::{Money, Period};
use crate::domain::billing::events::{BillCreated, BillConfirmed, BillSettled, BillSplitRecalculated, BillItemAdded};
use uuid::Uuid;
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct Bill {
    id: Uuid,
    household_id: Uuid,
    bill_type_id: Option<Uuid>,       // Optional link to template
    name: String,                     // e.g., "Water Bill Jan 2025"
    category: BillCategory,
    period: Period,
    total_amount: Money,
    status: BillStatus,
    split_method: SplitMethod,        // Default for bill (can be overridden per item)
    notes: Option<String>,
    created_by: Uuid,
    items: Vec<BillItem>,
    splits: Vec<BillSplit>,           // Bill-level splits (for non-PerItem)
    created_at: OffsetDateTime,
    confirmed_at: Option<OffsetDateTime>,
    settled_at: Option<OffsetDateTime>,
    blame: BlameInfo,                 // Who created this bill
    events: Vec<Box<dyn DomainEvent>>,
}

impl Bill {
    // ===== FACTORY: Manual Creation =====
    pub fn create_draft(
        household_id: Uuid,
        bill_type_id: Option<Uuid>,
        name: String,
        category: BillCategory,
        period: Period,
        total_amount: Money,
        notes: Option<String>,
        created_by: Uuid,
        items: Vec<BillItem>,
        splits: Vec<BillSplit>,
    ) -> Result<Self, DomainError> {
        let blame = BlameInfo::new_manual(created_by);
        
        // Validate based on split method
        match category.default_split_method() {
            SplitMethod::PerItem => {
                Self::validate_item_splits(&items, total_amount)?;
            }
            _ => {
                Self::validate_bill_splits(&splits, total_amount)?;
                Self::validate_items_sum(&items, total_amount)?;
            }
        }

        let bill = Bill {
            id: Uuid::new_v4(),
            household_id,
            bill_type_id,
            name,
            category,
            period,
            total_amount,
            status: BillStatus::Draft,
            split_method: category.default_split_method(),
            notes,
            created_by,
            items,
            splits,
            created_at: Utc::now(),
            confirmed_at: None,
            settled_at: None,
            blame,
            events: vec![],
        };

        bill.add_event(Box::new(BillCreated {
            bill_id: bill.id,
            household_id,
            category: bill.category,
            total_amount,
            created_by,
        }));

        Ok(bill)
    }

    // ===== FACTORY: From OCR Result =====
    pub fn create_from_ocr(
        household_id: Uuid,
        ocr_result: OcrResult,
        created_by: Uuid,
        member_map: &HashMap<String, Uuid>,  // OCR merchant → member hints
    ) -> Result<Self, DomainError> {
        let blame = BlameInfo::new_ocr(created_by, OcrMetadata {
            provider: "tesseract".to_string(),  // From OCR service
            confidence: ocr_result.confidence,
            raw_text: None,
            document_type: Some("nota_fiscal".to_string()),
        });

        let category = ocr_result.category_hint.unwrap_or(BillCategory::Other);
        let period = Period::new(
            ocr_result.issue_date.unwrap_or_else(|| Utc::now().date()),
            ocr_result.due_date.unwrap_or_else(|| Utc::now().date()),
        )?;

        // Convert OCR items to BillItems
        let items: Result<Vec<BillItem>, _> = ocr_result.items.into_iter().map(|ocr_item| {
            BillItem::new(
                Uuid::nil(), // Set by aggregate
                ocr_item.description,
                ocr_item.quantity.unwrap_or(Decimal::ONE),
                ocr_item.unit_price.unwrap_or(Money::ZERO),
                ocr_item.category_hint,
                category.default_split_method(),  // Use category default
                serde_json::json!({}),
                blame.clone(),
            )
        }).collect();
        let items = items?;

        // Auto-generate splits based on category default method
        let splits = Self::generate_default_splits(&category, ocr_result.total_amount, member_map, &blame)?;

        let bill = Bill {
            id: Uuid::new_v4(),
            household_id,
            bill_type_id: None,
            name: format!("{} - {}", ocr_result.merchant_name.unwrap_or("Receipt".to_string()), period.start().format("%b %Y")),
            category,
            period,
            total_amount: ocr_result.total_amount,
            status: BillStatus::Draft,
            split_method: category.default_split_method(),
            notes: Some(format!("OCR imported: confidence {:.0}%", ocr_result.confidence * 100.0)),
            created_by,
            items,
            splits,
            created_at: Utc::now(),
            confirmed_at: None,
            settled_at: None,
            blame,
            events: vec![],
        };

        bill.add_event(Box::new(BillCreated { ... }));
        Ok(bill)
    }

    // ===== FACTORY: Rehydrate =====
    pub fn reconstruct(...) -> Self { ... }  // No events

    // ===== COMMANDS =====
    pub fn confirm(&mut self, confirmed_by: Uuid) -> Result<(), DomainError> {
        match self.status {
            BillStatus::Draft => {
                // Final validation before confirming
                self.validate_all()?;
                
                self.status = BillStatus::Confirmed;
                self.confirmed_at = Some(Utc::now());
                let blame = BlameInfo::new_manual(confirmed_by);
                
                self.add_event(Box::new(BillConfirmed {
                    bill_id: self.id,
                    household_id: self.household_id,
                    confirmed_by,
                }));
                Ok(())
            }
            BillStatus::Confirmed => Err(DomainError::BillAlreadyConfirmed),
            BillStatus::Settled => Err(DomainError::BillAlreadySettled),
        }
    }

    pub fn settle(&mut self, settled_by: Uuid) -> Result<(), DomainError> {
        match self.status {
            BillStatus::Confirmed => {
                self.status = BillStatus::Settled;
                self.settled_at = Some(Utc::now());
                
                self.add_event(Box::new(BillSettled {
                    bill_id: self.id,
                    household_id: self.household_id,
                    settled_by,
                }));
                Ok(())
            }
            BillStatus::Draft => Err(DomainError::BillNotConfirmed),
            BillStatus::Settled => Err(DomainError::BillAlreadySettled),
        }
    }

    // Add item (for market receipts where items discovered incrementally)
    pub fn add_item(&mut self, item: BillItem, blame: BlameInfo) -> Result<(), DomainError> {
        if self.status != BillStatus::Draft {
            return Err(DomainError::BillNotEditable);
        }
        // Validate item total fits in bill total (or adjust bill total)
        self.items.push(item);
        self.add_event(Box::new(BillItemAdded { ... }));
        Ok(())
    }

    // Recalculate splits (admin changed weights)
    pub fn recalculate_splits(&mut self, new_splits: Vec<BillSplit>, blame: BlameInfo) -> Result<(), DomainError> {
        if self.status != BillStatus::Draft {
            return Err(DomainError::BillNotEditable);
        }
        Self::validate_bill_splits(&new_splits, self.total_amount)?;
        self.splits = new_splits;
        self.add_event(Box::new(BillSplitRecalculated {
            bill_id: self.id,
            household_id: self.household_id,
            recalculated_by: blame.inserted_by,
        }));
        Ok(())
    }

    // Update item splits (for PerItem method)
    pub fn update_item_splits(&mut self, item_id: Uuid, new_splits: Vec<BillItemSplit>, blame: BlameInfo) -> Result<(), DomainError> {
        if self.status != BillStatus::Draft {
            return Err(DomainError::BillNotEditable);
        }
        let item = self.items.iter_mut().find(|i| i.id() == item_id)
            .ok_or(DomainError::ItemNotFound)?;
        item.set_item_splits(new_splits)?;
        Ok(())
    }

    // ===== VALIDATION HELPERS =====
    fn validate_bill_splits(splits: &[BillSplit], total: Money) -> Result<(), DomainError> {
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

    fn validate_item_splits(items: &[BillItem], total: Money) -> Result<(), DomainError> {
        // For PerItem: each item must have splits summing to item total
        for item in items {
            if item.split_method() == SplitMethod::PerItem {
                let sum: Money = item.splits().iter()
                    .try_fold(Money::ZERO, |acc, s| acc.add(s.amount_calculated()))?;
                if sum != item.total_price() {
                    return Err(DomainError::ItemSplitAmountMismatch);
                }
            }
        }
        // Sum of all items must equal bill total
        Self::validate_items_sum(items, total)
    }

    fn validate_items_sum(items: &[BillItem], total: Money) -> Result<(), DomainError> {
        let sum: Money = items.iter()
            .try_fold(Money::ZERO, |acc, i| acc.add(i.total_price()))?;
        if sum != total {
            return Err(DomainError::ItemsTotalMismatch);
        }
        Ok(())
    }

    fn validate_all(&self) -> Result<(), DomainError> {
        match self.split_method {
            SplitMethod::PerItem => Self::validate_item_splits(&self.items, self.total_amount),
            _ => {
                Self::validate_bill_splits(&self.splits, self.total_amount)?;
                Self::validate_items_sum(&self.items, self.total_amount)
            }
        }
    }

    fn generate_default_splits(
        category: &BillCategory,
        total: Money,
        member_map: &HashMap<String, Uuid>,
        blame: &BlameInfo,
    ) -> Result<Vec<BillSplit>, DomainError> {
        // Implementation depends on split method and available members
        // This would use SplitCalculator domain service
        Ok(vec![])
    }

    // ===== EVENTS =====
    pub fn take_events(&mut self) -> Vec<Box<dyn DomainEvent>> {
        std::mem::take(&mut self.events)
    }

    fn add_event(&mut self, event: Box<dyn DomainEvent>) {
        self.events.push(event);
    }

    // Getters...
}
```

---

## Domain Events

```rust
// domain/billing/events/bill_events.rs
use crate::domain::billing::value_objects::{BillCategory, BlameInfo};
use crate::domain::common::value_objects::Money;
use uuid::Uuid;
use time::OffsetDateTime;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct BillCreated {
    pub bill_id: Uuid,
    pub household_id: Uuid,
    pub bill_type_id: Option<Uuid>,
    pub category: BillCategory,
    pub total_amount: Money,
    pub created_by: Uuid,
    pub blame: BlameInfo,
    pub occurred_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillConfirmed {
    pub bill_id: Uuid,
    pub household_id: Uuid,
    pub confirmed_by: Uuid,
    pub occurred_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillSettled {
    pub bill_id: Uuid,
    pub household_id: Uuid,
    pub settled_by: Uuid,
    pub occurred_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillSplitRecalculated {
    pub bill_id: Uuid,
    pub household_id: Uuid,
    pub recalculated_by: Uuid,
    pub occurred_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillItemAdded {
    pub bill_id: Uuid,
    pub item_id: Uuid,
    pub description: String,
    pub amount: Money,
    pub added_by: Uuid,
    pub occurred_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
pub struct BillTypeCreated {
    pub bill_type_id: Uuid,
    pub household_id: Uuid,
    pub category: BillCategory,
    pub created_by: Uuid,
    pub occurred_at: OffsetDateTime,
}
```

---

## Domain Services

### SplitCalculator (Extended)
```rust
// domain/billing/services/split_calculator.rs
use crate::domain::billing::aggregates::Bill;
use crate::domain::billing::entities::{BillSplit, BillItemSplit};
use crate::domain::billing::value_objects::{BillCategory, SplitMethod, BlameInfo};
use crate::domain::common::value_objects::{Money, Weight};
use crate::domain::user::aggregates::User;
use std::collections::HashMap;

pub struct SplitCalculator;

impl SplitCalculator {
    /// Calculate bill-level splits from member default weights
    pub fn calculate_bill_splits(
        total: Money,
        users: &[User],
        split_method: SplitMethod,
        blame: BlameInfo,
    ) -> Result<Vec<BillSplit>, DomainError> {
        match split_method {
            SplitMethod::Equal => {
                let weight = Weight::from_basis_points(10000 / users.len() as u32)?;
                users.iter().map(|u| {
                    BillSplit::new(Uuid::nil(), u.id(), weight, total, false, blame.clone())
                }).collect()
            }
            SplitMethod::Proportional => {
                let weights: Vec<Weight> = users.iter().map(|u| u.weight_default()).collect();
                let amounts = total.split_proportional(&weights)?;
                
                users.iter().zip(amounts).zip(weights)
                    .map(|((user, amount), weight)| BillSplit::new(
                        Uuid::nil(), user.id(), weight, total, false, blame.clone()
                    ).map(|mut split| { split.amount_calculated = amount; split }))
                    .collect()
            }
            SplitMethod::PerItem => {
                // Bill-level splits not used for PerItem
                Ok(vec![])
            }
            SplitMethod::Custom => {
                // Custom splits provided externally
                Ok(vec![])
            }
        }
    }

    /// Calculate per-item splits (for Market/Provisions)
    pub fn calculate_item_splits(
        item: &BillItem,
        users: &[User],
        blame: BlameInfo,
    ) -> Result<Vec<BillItemSplit>, DomainError> {
        // Default: proportional to member weights
        let weights: Vec<Weight> = users.iter().map(|u| u.weight_default()).collect();
        let amounts = item.total_price().split_proportional(&weights)?;
        
        users.iter().zip(amounts).zip(weights)
            .map(|((user, amount), weight)| BillItemSplit::new(
                item.id(), user.id(), weight, item.total_price(), false
            ).map(|mut split| { split.amount_calculated = amount; split }))
            .collect()
    }

    /// Recalculate with usage factors (IoT-adjusted)
    pub fn adjust_by_usage(
        total: Money,
        base_splits: &[BillSplit],
        usage_factors: &HashMap<Uuid, f64>,
        blame: BlameInfo,
    ) -> Result<Vec<BillSplit>, DomainError> {
        // Same as clean-architecture.md implementation
        ...
    }
}
```

### OCRService (Port)
```rust
// domain/billing/services/ocr_service.rs
use crate::domain::billing::value_objects::OcrResult;
use async_trait::async_trait;

#[async_trait]
pub trait OcrService: Send + Sync {
    async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError>;
    async fn process_pdf(&self, pdf_bytes: &[u8]) -> Result<OcrResult, OcrError>;
    fn supported_formats(&self) -> Vec<String>;
}

#[derive(Debug, thiserror::Error)]
pub enum OcrError {
    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),
    #[error("Processing failed: {0}")]
    ProcessingFailed(String),
    #[error("Low confidence: {0}")]
    LowConfidence(f32),
}
```

---

## Commands (Application Layer)

### CreateBillFromOCRCommand
```rust
// application/billing/commands/create_bill_from_ocr.rs
use crate::domain::billing::value_objects::OcrResult;
use crate::application::common::dto::OcrInputDto;

#[derive(Debug, Clone)]
pub struct CreateBillFromOCRCommand {
    pub household_id: Uuid,
    pub ocr_result: OcrResult,
    pub created_by: Uuid,
    pub member_hints: HashMap<String, Uuid>,  // Merchant hints → member IDs
}

impl CreateBillFromOCRCommand {
    pub async fn try_from_input(
        input: CreateBillFromOCRInput,
        ocr_service: &dyn OcrService,
    ) -> Result<Self, ApplicationError> {
        // 1. Process OCR
        let ocr_result = match input.source {
            OcrInputSource::Image(bytes) => ocr_service.process_image(&bytes).await?,
            OcrInputSource::Pdf(bytes) => ocr_service.process_pdf(&bytes).await?,
        };

        // 2. Validate confidence threshold
        if ocr_result.confidence < 0.7 {
            return Err(ApplicationError::OcrConfidenceTooLow(ocr_result.confidence));
        }

        Ok(Self {
            household_id: input.household_id,
            ocr_result,
            created_by: input.created_by,
            member_hints: input.member_hints,
        })
    }
}
```

### CreateBillCommand (Manual)
```rust
// application/billing/commands/create_bill.rs
#[derive(Debug, Clone)]
pub struct CreateBillCommand {
    pub household_id: Uuid,
    pub bill_type_id: Option<Uuid>,
    pub name: String,
    pub category: BillCategory,
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub total_amount: Money,
    pub notes: Option<String>,
    pub items: Vec<CreateBillItemCommand>,
    pub splits: Option<Vec<CreateBillSplitCommand>>,  // Optional: auto-calc if not provided
    pub created_by: Uuid,
}

#[derive(Debug, Clone)]
pub struct CreateBillItemCommand {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Money,
    pub category: Option<ItemCategory>,
    pub split_method: Option<SplitMethod>,  // Override bill default
}

#[derive(Debug, Clone)]
pub struct CreateBillSplitCommand {
    pub user_id: Uuid,
    pub weight: Weight,
    pub is_custom: bool,
}
```

### ConfirmBillCommand, SettleBillCommand, UpdateBillSplitsCommand
```rust
// Standard command patterns...
```

---

## Repository Ports

```rust
// domain/billing/repositories/bill_repository.rs
use crate::domain::billing::aggregates::Bill;
use crate::domain::billing::entities::{BillItem, BillSplit};

#[async_trait]
pub trait BillRepository: Send + Sync {
    async fn save(&self, bill: &Bill) -> Result<(), DomainError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Bill>, DomainError>;
    async fn find_by_id_with_relations(&self, id: Uuid) -> Result<Option<BillWithRelations>, DomainError>;
    async fn list(&self, filter: BillFilter) -> Result<Vec<Bill>, DomainError>;
    async fn get_monthly_balances(&self, household_id: Uuid, month: NaiveDate) -> Result<Vec<UserBalanceDto>, DomainError>;
    async fn get_spending_by_category(&self, household_id: Uuid, period: Period) -> Result<Vec<CategorySpendingDto>, DomainError>;
    async fn find_by_bill_type(&self, bill_type_id: Uuid) -> Result<Vec<Bill>, DomainError>;
}

#[derive(Debug, Clone, Default)]
pub struct BillFilter {
    pub household_id: Uuid,
    pub bill_type_id: Option<Uuid>,
    pub category: Option<BillCategory>,
    pub status: Option<BillStatus>,
    pub period_start: Option<NaiveDate>,
    pub period_end: Option<NaiveDate>,
    pub created_by: Option<Uuid>,
    pub cursor: Option<Uuid>,
    pub limit: u32,
}

pub struct BillWithRelations {
    pub bill: Bill,
    pub items: Vec<BillItem>,
    pub splits: Vec<BillSplit>,
}
```

```rust
// domain/billing/repositories/bill_type_repository.rs
#[async_trait]
pub trait BillTypeRepository: Send + Sync {
    async fn save(&self, bill_type: &BillType) -> Result<(), DomainError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<BillType>, DomainError>;
    async fn list_active(&self, household_id: Uuid) -> Result<Vec<BillType>, DomainError>;
    async fn find_by_category(&self, household_id: Uuid, category: BillCategory) -> Result<Vec<BillType>, DomainError>;
}
```

---

## Infrastructure: OCR Implementations

```rust
// infrastructure/external/ocr/tesseract_service.rs
use crate::domain::billing::services::OcrService;
use crate::domain::billing::value_objects::{OcrResult, OcrItem, BillCategory, OcrMetadata};
use crate::domain::common::value_objects::Money;

pub struct TesseractOcrService {
    // Tesseract CLI or library binding
}

#[async_trait]
impl OcrService for TesseractOcrService {
    async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        // 1. Save temp file
        // 2. Run tesseract with Portuguese language
        // 3. Parse output into structured OcrResult
        // 4. Detect category from merchant keywords
        // 5. Extract items, totals, dates
        
        // Pattern matching for Brazilian notas fiscais
        // - CNPJ regex
        // - Valor total regex
        // - Item lines parsing
    }

    async fn process_pdf(&self, pdf_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        // Convert PDF to images first, then process
    }

    fn supported_formats(&self) -> Vec<String> {
        vec!["image/png".to_string(), "image/jpeg".to_string(), "application/pdf".to_string()]
    }
}
```

```rust
// infrastructure/external/ocr/api_ocr_service.rs
pub struct ApiOcrService {
    client: reqwest::Client,
    api_key: String,
    endpoint: String,
}

#[async_trait]
impl OcrService for ApiOcrService {
    async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        // Upload to API (AWS Textract, Google Vision, Azure Form Recognizer)
        // Parse structured response
    }
    ...
}
```

---

## Use Cases (Application Services)

### CreateBillFromOCRUseCase
```rust
// application/billing/commands/create_bill_from_ocr_use_case.rs
use crate::application::common::interfaces::{UnitOfWork, EventPublisher, OcrService};
use crate::domain::billing::aggregates::Bill;
use crate::domain::billing::repositories::BillRepository;
use crate::domain::user::repositories::UserRepository;

pub struct CreateBillFromOCRUseCase<U: UnitOfWork> {
    uow: U,
    bill_repo: BillRepository,
    user_repo: UserRepository,
    event_publisher: EventPublisher,
    ocr_service: Box<dyn OcrService>,
}

impl<U: UnitOfWork> CreateBillFromOCRUseCase<U> {
    pub async fn execute(&self, cmd: CreateBillFromOCRCommand) -> Result<Bill, ApplicationError> {
        // 1. Get household members for split calculation
        let members = self.user_repo.list_by_household(cmd.household_id).await?;

        // 2. Create Bill aggregate from OCR
        let mut bill = Bill::create_from_ocr(
            cmd.household_id,
            cmd.ocr_result,
            cmd.created_by,
            &cmd.member_hints,
        )?;

        // 3. Calculate splits using SplitCalculator
        let splits = SplitCalculator::calculate_bill_splits(
            bill.total_amount(),
            &members,
            bill.split_method(),
            BlameInfo::new_manual(cmd.created_by),
        )?;
        // Apply splits to bill (would need method on Bill)
        
        // 4. Persist
        async with self.uow.begin() {
            self.bill_repo.save(&bill).await?;
        }.await?;

        // 5. Publish events
        for event in bill.take_events() {
            self.event_publisher.publish(event).await?;
        }

        Ok(bill)
    }
}
```

---

## API Design (Following api-design skill)

### Endpoints

```
POST   /api/v1/bills                           # Create manual bill
POST   /api/v1/bills/from-ocr                  # Create from OCR upload
GET    /api/v1/bills                           # List bills (paginated, filtered)
GET    /api/v1/bills/:id                       # Get bill with items/splits
PUT    /api/v1/bills/:id                       # Update bill (draft only)
POST   /api/v1/bills/:id/confirm               # Confirm bill (Draft → Confirmed)
POST   /api/v1/bills/:id/settle                # Settle bill (Confirmed → Settled)
POST   /api/v1/bills/:id/recalculate-splits    # Recalculate splits
POST   /api/v1/bills/:id/items                 # Add item to bill
PUT    /api/v1/bills/:id/items/:item_id/splits # Update item splits (PerItem)

POST   /api/v1/bill-types                      # Create bill type template
GET    /api/v1/bill-types                      # List bill types
GET    /api/v1/bill-types/:id                  # Get bill type
PUT    /api/v1/bill-types/:id                  # Update bill type
DELETE /api/v1/bill-types/:id                  # Deactivate bill type

GET    /api/v1/billing/balances?month=2025-01  # Monthly balances per user
GET    /api/v1/billing/spending?month=2025-01  # Spending by category
GET    /api/v1/billing/summary?month=2025-01   # Bill summary
```

### Request/Response Examples

```json
// POST /api/v1/bills/from-ocr
// multipart/form-data
// file: <image/pdf>
// member_hints: {"mercado_joao": "user-uuid-1"} (optional)

// Response 201 Created
{
  "data": {
    "id": "bill-uuid",
    "name": "Mercado João - Jan 2025",
    "category": "Market",
    "period": { "start": "2025-01-15", "end": "2025-01-15" },
    "total_amount": { "cents": 24590 },
    "status": "Draft",
    "split_method": "PerItem",
    "items": [
      {
        "id": "item-uuid",
        "description": "Arroz 5kg",
        "quantity": "1",
        "unit_price": { "cents": 2590 },
        "total_price": { "cents": 2590 },
        "category": "Food",
        "split_method": "PerItem",
        "splits": [
          { "user_id": "user-1", "weight": 5000, "amount_calculated": { "cents": 1295 } },
          { "user_id": "user-2", "weight": 5000, "amount_calculated": { "cents": 1295 } }
        ]
      }
    ],
    "blame": {
      "inserted_by": "user-1",
      "inserted_at": "2025-01-20T10:30:00Z",
      "source": "OCR",
      "ocr_metadata": {
        "provider": "tesseract",
        "confidence": 0.92,
        "document_type": "nota_fiscal"
      }
    }
  }
}
```

```json
// POST /api/v1/bills (manual)
{
  "bill_type_id": "optional-uuid",
  "name": "IPTU 2025",
  "category": "TaxIPTU",
  "period_start": "2025-01-01",
  "period_end": "2025-12-31",
  "total_amount": { "cents": 120000 },
  "notes": "Annual property tax",
  "items": [
    { "description": "IPTU 2025", "quantity": "1", "unit_price": { "cents": 120000 }, "category": "Other" }
  ],
  "splits": [
    { "user_id": "user-1", "weight": 5000, "is_custom": false },
    { "user_id": "user-2", "weight": 5000, "is_custom": false }
  ]
}
```

---

## Database Schema (PostgreSQL)

```sql
-- bills table
CREATE TABLE bills (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id UUID NOT NULL REFERENCES households(id),
    bill_type_id UUID REFERENCES bill_types(id),
    name VARCHAR(255) NOT NULL,
    category VARCHAR(50) NOT NULL,
    period_start DATE NOT NULL,
    period_end DATE NOT NULL,
    total_amount_cents BIGINT NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'Draft',
    split_method VARCHAR(20) NOT NULL,
    notes TEXT,
    created_by UUID NOT NULL REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    confirmed_at TIMESTAMPTZ,
    settled_at TIMESTAMPTZ,
    blame_json JSONB NOT NULL
);

-- bill_items table
CREATE TABLE bill_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bill_id UUID NOT NULL REFERENCES bills(id) ON DELETE CASCADE,
    description TEXT NOT NULL,
    quantity NUMERIC(10,3) NOT NULL,
    unit_price_cents BIGINT NOT NULL,
    total_price_cents BIGINT NOT NULL,
    category VARCHAR(50),
    split_method VARCHAR(20) NOT NULL,
    metadata JSONB DEFAULT '{}',
    blame_json JSONB NOT NULL
);

-- bill_splits (bill-level)
CREATE TABLE bill_splits (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bill_id UUID NOT NULL REFERENCES bills(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id),
    weight_bps INTEGER NOT NULL,
    amount_calculated_cents BIGINT NOT NULL,
    is_custom BOOLEAN NOT NULL DEFAULT FALSE,
    blame_json JSONB NOT NULL
);

-- bill_item_splits (per-item, for PerItem method)
CREATE TABLE bill_item_splits (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bill_item_id UUID NOT NULL REFERENCES bill_items(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id),
    weight_bps INTEGER NOT NULL,
    amount_calculated_cents BIGINT NOT NULL,
    is_custom BOOLEAN NOT NULL DEFAULT FALSE
);

-- bill_types table
CREATE TABLE bill_types (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id UUID NOT NULL REFERENCES households(id),
    name VARCHAR(255) NOT NULL,
    category VARCHAR(50) NOT NULL,
    default_split_method VARCHAR(20) NOT NULL,
    recurrence_json JSONB,
    default_items_json JSONB DEFAULT '[]',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Indexes
CREATE INDEX idx_bills_household_period ON bills(household_id, period_start DESC);
CREATE INDEX idx_bills_status ON bills(status);
CREATE INDEX idx_bills_category ON bills(category);
CREATE INDEX idx_bill_items_bill ON bill_items(bill_id);
CREATE INDEX idx_bill_splits_bill ON bill_splits(bill_id);
CREATE INDEX idx_bill_item_splits_item ON bill_item_splits(bill_item_id);
```

---

## Module Structure

```
modules/billing/
├── domain/
│   ├── aggregates/
│   │   ├── bill.rs
│   │   └── bill_type.rs
│   ├── entities/
│   │   ├── bill_item.rs
│   │   ├── bill_split.rs
│   │   └── bill_item_split.rs
│   ├── value_objects/
│   │   ├── bill_category.rs
│   │   ├── split_method.rs
│   │   ├── bill_status.rs
│   │   ├── blame_info.rs
│   │   ├── ocr_result.rs
│   │   └── item_category.rs
│   ├── repositories/
│   │   ├── bill_repository.rs
│   │   └── bill_type_repository.rs
│   ├── services/
│   │   ├── split_calculator.rs
│   │   └── ocr_service.rs
│   ├── events/
│   │   └── bill_events.rs
│   └── errors.rs
├── application/
│   ├── commands/
│   │   ├── create_bill.rs
│   │   ├── create_bill_from_ocr.rs
│   │   ├── confirm_bill.rs
│   │   ├── settle_bill.rs
│   │   ├── update_bill_splits.rs
│   │   ├── create_bill_type.rs
│   │   └── update_bill_type.rs
│   ├── queries/
│   │   ├── get_bill.rs
│   │   ├── list_bills.rs
│   │   ├── get_monthly_balances.rs
│   │   └── get_spending_by_category.rs
│   ├── ports/
│   │   ├── bill_repository_port.rs
│   │   ├── bill_type_repository_port.rs
│   │   ├── user_repository_port.rs
│   │   ├── ocr_service_port.rs
│   │   └── event_publisher_port.rs
│   ├── handlers/
│   │   ├── bill_command_handler.rs
│   │   ├── bill_query_handler.rs
│   │   └── bill_type_handler.rs
│   ├── dtos/
│   │   ├── create_bill_input.rs
│   │   ├── create_bill_from_ocr_input.rs
│   │   ├── bill_view.rs
│   │   └── bill_summary.rs
│   └── errors.rs
├── infrastructure/
│   ├── persistence/
│   │   ├── postgres/
│   │   │   ├── repositories/
│   │   │   │   ├── bill_repository_impl.rs
│   │   │   │   ├── bill_type_repository_impl.rs
│   │   │   │   └── mappers.rs
│   │   │   └── migrations/
│   ├── external/
│   │   ├── ocr/
│   │   │   ├── tesseract_service.rs
│   │   │   ├── paddle_ocr_service.rs
│   │   │   └── api_ocr_service.rs
│   ├── messaging/
│   │   └── valkey_event_publisher.rs
│   └── api/
│       ├── routes/
│       │   ├── bill_routes.rs
│       │   └── bill_type_routes.rs
│       └── dto/
│           ├── request/
│           └── response/
└── mod.rs
```

---

## Key Design Decisions

| Decision | Rationale |
|----------|-----------|
| **BillItem has split_method** | Allows Market receipts (PerItem) while Utility bills use Proportional |
| **BillItemSplit separate from BillSplit** | Per-item granularity for market receipts; bill-level for utilities |
| **BlameInfo on everything** | Full audit trail: who, when, source (Manual/OCR), OCR metadata |
| **BillType as aggregate** | Templates for recurring bills with default items/split method |
| **OCR as domain service (port)** | Swappable providers (Tesseract, PaddleOCR, Cloud APIs) |
| **Category drives default split method** | Utility=Proportional, Market=PerItem, Tax=Equal |
| **GasCanister as separate category** | Distinguishes piped gas (utility) from canister (unit product) |
| **Draft/Confirmed/Settled status** | Clear lifecycle with validation at each transition |

---

## Test Scenarios (TDD)

### Domain Tests
- [ ] BillCategory default_split_method matches requirements
- [ ] Bill::create_from_ocr parses OcrResult correctly
- [ ] Bill::add_item only works in Draft status
- [ ] PerItem split validation: item splits sum to item total
- [ ] BillSplitRecalculated event emitted on split change
- [ ] BlameInfo captures OCR metadata correctly

### Application Tests (mockall)
- [ ] CreateBillFromOCRUseCase calls OCR service, validates confidence
- [ ] CreateBillUseCase calculates splits via SplitCalculator
- [ ] ConfirmBillUseCase validates before transition
- [ ] UpdateBillSplitsUseCase emits BillSplitRecalculated

### Integration Tests (testcontainers)
- [ ] Full OCR → Bill flow with real Tesseract
- [ ] Concurrent split recalculation (SELECT FOR UPDATE)
- [ ] Bill type recurrence generates bills correctly

### Contract Tests
- [ ] POST /bills/from-ocr accepts multipart, returns 201
- [ ] GET /bills?category=Market filters correctly
- [ ] POST /bills/:id/confirm returns 409 if already Confirmed

---

*This design follows the patterns in `docs/domain-modeling-guidelines.md` and `docs/clean-architecture.md`. Ready for TDD implementation.*