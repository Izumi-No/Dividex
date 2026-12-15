use crate::modules::billing::application::errors::ApplicationError;
use crate::modules::billing::domain::aggregates::{BillTypeItem, RecurrenceRule};
use crate::modules::billing::domain::value_objects::BillCategory;
use crate::modules::household::domain::value_objects::MemberId;
use crate::modules::household::domain::value_objects::{HouseholdId, Money};
use garde::Validate;
use rust_decimal::Decimal;
use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct CreateBillTypeCommand {
    pub household_id: HouseholdId,
    pub name: String,
    pub category: BillCategory,
    pub recurrence: Option<RecurrenceRule>,
    pub default_items: Vec<BillTypeItem>,
    pub created_by: MemberId,
}

impl CreateBillTypeCommand {
    pub fn try_from_input(input: CreateBillTypeInput) -> Result<Self, ApplicationError> {
        input.validate(&())?;

        let category = input
            .category
            .parse()
            .map_err(|_| ApplicationError::Validation("Invalid bill category".to_string()))?;

        let recurrence = input.recurrence.map(|r| {
            let frequency = r
                .frequency
                .parse()
                .map_err(|_| {
                    ApplicationError::Validation("Invalid recurrence frequency".to_string())
                })
                .unwrap();
            RecurrenceRule {
                frequency,
                day_of_month: r.day_of_month,
                month_of_year: r.month_of_year,
            }
        });

        let default_items: Result<Vec<BillTypeItem>, ApplicationError> = input
            .default_items
            .into_iter()
            .map(|item| {
                let split_method = item.split_method.parse().map_err(|_| {
                    ApplicationError::Validation("Invalid split method".to_string())
                })?;
                let category = item.category.map(|c| c.parse()).transpose().map_err(|_| {
                    ApplicationError::Validation("Invalid item category".to_string())
                })?;
                Ok(BillTypeItem {
                    description: item.description,
                    quantity: item.quantity,
                    unit_price: item.unit_price,
                    category,
                    split_method,
                })
            })
            .collect();

        Ok(Self {
            household_id: input.household_id,
            name: input.name,
            category,
            recurrence,
            default_items: default_items?,
            created_by: input.created_by,
        })
    }
}

#[derive(Debug, Clone, Deserialize, Validate)]
pub struct CreateBillTypeInput {
    pub household_id: HouseholdId,
    #[garde(length(min = 1, max = 255))]
    pub name: String,
    pub category: String,
    pub recurrence: Option<RecurrenceRuleInput>,
    pub default_items: Vec<BillTypeItemInput>,
    pub created_by: MemberId,
}

#[derive(Debug, Clone, Deserialize, Validate)]
pub struct RecurrenceRuleInput {
    pub frequency: String,
    pub day_of_month: Option<u8>,
    pub month_of_year: Option<u8>,
}

#[derive(Debug, Clone, Deserialize, Validate)]
pub struct BillTypeItemInput {
    #[garde(length(min = 1, max = 500))]
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Money,
    pub category: Option<String>,
    pub split_method: String,
}
