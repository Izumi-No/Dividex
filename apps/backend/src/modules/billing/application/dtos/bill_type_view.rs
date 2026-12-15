use crate::modules::billing::application::dtos::output::MoneyView;
use crate::modules::billing::domain::aggregates::BillType;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillTypeView {
    pub id: Uuid,
    pub household_id: Uuid,
    pub name: String,
    pub category: String,
    pub default_split_method: String,
    pub recurrence: Option<RecurrenceRuleView>,
    pub default_items: Vec<BillTypeItemView>,
    pub is_active: bool,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

impl From<&BillType> for BillTypeView {
    fn from(bill_type: &BillType) -> Self {
        Self {
            id: bill_type.id().into(),
            household_id: bill_type.household_id().into(),
            name: bill_type.name().to_string(),
            category: bill_type.category().to_string(),
            default_split_method: bill_type.default_split_method().to_string(),
            recurrence: bill_type.recurrence().map(RecurrenceRuleView::from),
            default_items: bill_type
                .default_items()
                .iter()
                .map(BillTypeItemView::from)
                .collect(),
            is_active: bill_type.is_active(),
            created_at: bill_type.created_at(),
            updated_at: bill_type.updated_at(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurrenceRuleView {
    pub frequency: String,
    pub day_of_month: Option<u8>,
    pub month_of_year: Option<u8>,
}

impl From<&crate::modules::billing::domain::aggregates::RecurrenceRule> for RecurrenceRuleView {
    fn from(rule: &crate::modules::billing::domain::aggregates::RecurrenceRule) -> Self {
        Self {
            frequency: rule.frequency.to_string(),
            day_of_month: rule.day_of_month,
            month_of_year: rule.month_of_year,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillTypeItemView {
    pub description: String,
    pub quantity: rust_decimal::Decimal,
    pub unit_price: MoneyView,
    pub category: Option<String>,
    pub split_method: String,
}

impl From<&crate::modules::billing::domain::aggregates::BillTypeItem> for BillTypeItemView {
    fn from(item: &crate::modules::billing::domain::aggregates::BillTypeItem) -> Self {
        Self {
            description: item.description.clone(),
            quantity: item.quantity,
            unit_price: MoneyView::from(item.unit_price),
            category: item.category.map(|c| c.to_string()),
            split_method: item.split_method.to_string(),
        }
    }
}
