use crate::modules::billing::domain::errors::BillingError;
use crate::modules::billing::domain::events::DomainEvent;
use crate::modules::billing::domain::value_objects::{
    BillCategory, BillItemId, BillTypeId, ItemCategory, SplitMethod,
};
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId, Money};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurrenceFrequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl std::fmt::Display for RecurrenceFrequency {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecurrenceFrequency::Daily => write!(f, "daily"),
            RecurrenceFrequency::Weekly => write!(f, "weekly"),
            RecurrenceFrequency::Monthly => write!(f, "monthly"),
            RecurrenceFrequency::Yearly => write!(f, "yearly"),
        }
    }
}

impl std::str::FromStr for RecurrenceFrequency {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "daily" => Ok(Self::Daily),
            "weekly" => Ok(Self::Weekly),
            "monthly" => Ok(Self::Monthly),
            "yearly" => Ok(Self::Yearly),
            other => Err(format!("invalid recurrence frequency: {}", other)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurrenceRule {
    pub frequency: RecurrenceFrequency,
    pub day_of_month: Option<u8>,
    pub month_of_year: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillTypeItem {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Money,
    pub category: Option<ItemCategory>,
    pub split_method: SplitMethod,
}

impl BillTypeItem {
    pub fn new(
        description: String,
        quantity: Decimal,
        unit_price: Money,
        category: Option<ItemCategory>,
        split_method: SplitMethod,
    ) -> Self {
        Self {
            description,
            quantity,
            unit_price,
            category,
            split_method,
        }
    }

    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn quantity(&self) -> Decimal {
        self.quantity
    }
    pub fn unit_price(&self) -> Money {
        self.unit_price
    }
    pub fn category(&self) -> Option<ItemCategory> {
        self.category
    }
    pub fn split_method(&self) -> SplitMethod {
        self.split_method
    }
    pub fn id(&self) -> BillItemId {
        BillItemId::nil()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillType {
    id: BillTypeId,
    household_id: HouseholdId,
    name: String,
    category: BillCategory,
    default_split_method: SplitMethod,
    recurrence: Option<RecurrenceRule>,
    default_items: Vec<BillTypeItem>,
    is_active: bool,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    #[serde(skip)]
    events: Vec<DomainEvent>,
}

impl BillType {
    pub fn create(
        household_id: HouseholdId,
        name: String,
        category: BillCategory,
        recurrence: Option<RecurrenceRule>,
        default_items: Vec<BillTypeItem>,
        created_by: MemberId,
    ) -> Result<Self, BillingError> {
        if name.trim().is_empty() {
            return Err(BillingError::InvalidBillCategory);
        }

        let mut bill_type = BillType {
            id: BillTypeId::default(),
            household_id,
            name,
            category,
            default_split_method: category.default_split_method(),
            recurrence,
            default_items,
            is_active: true,
            created_at: OffsetDateTime::now_utc(),
            updated_at: OffsetDateTime::now_utc(),
            events: vec![],
        };

        bill_type.add_event(DomainEvent::BillTypeCreated {
            bill_type_id: bill_type.id,
            household_id: bill_type.household_id,
            category: bill_type.category,
            created_by,
            occurred_at: bill_type.created_at,
        });

        Ok(bill_type)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstruct(
        id: BillTypeId,
        household_id: HouseholdId,
        name: String,
        category: BillCategory,
        default_split_method: SplitMethod,
        recurrence: Option<RecurrenceRule>,
        default_items: Vec<BillTypeItem>,
        is_active: bool,
        created_at: OffsetDateTime,
        updated_at: OffsetDateTime,
    ) -> Self {
        BillType {
            id,
            household_id,
            name,
            category,
            default_split_method,
            recurrence,
            default_items,
            is_active,
            created_at,
            updated_at,
            events: vec![],
        }
    }

    pub fn update_config(
        &mut self,
        name: String,
        category: BillCategory,
        recurrence: Option<RecurrenceRule>,
    ) {
        self.name = name;
        self.category = category;
        self.default_split_method = category.default_split_method();
        self.recurrence = recurrence;
        self.updated_at = OffsetDateTime::now_utc();
    }

    pub fn deactivate(&mut self) {
        self.is_active = false;
        self.updated_at = OffsetDateTime::now_utc();
    }

    pub fn take_events(&mut self) -> Vec<DomainEvent> {
        std::mem::take(&mut self.events)
    }

    fn add_event(&mut self, event: DomainEvent) {
        self.events.push(event);
    }

    pub fn id(&self) -> BillTypeId {
        self.id
    }
    pub fn household_id(&self) -> HouseholdId {
        self.household_id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn category(&self) -> BillCategory {
        self.category
    }
    pub fn default_split_method(&self) -> SplitMethod {
        self.default_split_method
    }
    pub fn recurrence(&self) -> Option<&RecurrenceRule> {
        self.recurrence.as_ref()
    }
    pub fn default_items(&self) -> &[BillTypeItem] {
        &self.default_items
    }
    pub fn is_active(&self) -> bool {
        self.is_active
    }
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }
    pub fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }
}
