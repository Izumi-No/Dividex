use crate::modules::billing::application::errors::ApplicationError;
use crate::modules::billing::domain::value_objects::{
    BillCategory, BillTypeId, ItemCategory, SplitMethod,
};
use crate::modules::household::domain::value_objects::MemberId;
use crate::modules::household::domain::value_objects::{HouseholdId, Money, Period, Weight};
use garde::Validate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateBillItemCommand {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Money,
    pub category: Option<ItemCategory>,
    pub split_method: Option<SplitMethod>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateBillSplitCommand {
    pub member_id: MemberId,
    pub weight: Weight,
    pub is_custom: bool,
}

#[derive(Debug, Clone)]
pub struct CreateBillCommand {
    pub household_id: HouseholdId,
    pub bill_type_id: Option<BillTypeId>,
    pub name: String,
    pub category: BillCategory,
    pub period: Period,
    pub total_amount: Money,
    pub notes: Option<String>,
    pub items: Vec<CreateBillItemCommand>,
    pub splits: Option<Vec<CreateBillSplitCommand>>,
    pub created_by: MemberId,
}

impl CreateBillCommand {
    pub fn try_from_input(
        input: CreateBillInput,
        _household_members: &[MemberId], // For weight validation
    ) -> Result<Self, ApplicationError> {
        input.validate(&())?;

        let period = Period::new(input.period_start, input.period_end)
            .map_err(|e| ApplicationError::Validation(e.to_string()))?;

        let category: BillCategory = input
            .category
            .parse()
            .map_err(|_| ApplicationError::Validation("Invalid bill category".to_string()))?;

        let bill_type_id = input.bill_type_id;

        let items: Result<Vec<_>, ApplicationError> = input
            .items
            .into_iter()
            .map(|item| {
                let item_category: Option<ItemCategory> = match item.category {
                    Some(c) => Some(c.parse().map_err(|_| {
                        ApplicationError::Validation("Invalid item category".to_string())
                    })?),
                    None => None,
                };
                let split_method: SplitMethod = match item.split_method {
                    Some(s) => s.parse().map_err(|_| {
                        ApplicationError::Validation("Invalid split method".to_string())
                    })?,
                    None => category.default_split_method(),
                };
                Ok(CreateBillItemCommand {
                    description: item.description,
                    quantity: item.quantity,
                    unit_price: item.unit_price,
                    category: item_category,
                    split_method: Some(split_method),
                })
            })
            .collect();
        let items = items?;

        let splits = if let Some(splits_input) = input.splits {
            let splits: Result<Vec<_>, ApplicationError> = splits_input
                .into_iter()
                .map(|s| {
                    let weight = Weight::from_basis_points(s.weight_bps)
                        .map_err(|e| ApplicationError::Validation(e.to_string()))?;
                    Ok(CreateBillSplitCommand {
                        member_id: s.member_id,
                        weight,
                        is_custom: s.is_custom,
                    })
                })
                .collect();
            Some(splits?)
        } else {
            None
        };

        Ok(Self {
            household_id: input.household_id,
            bill_type_id,
            name: input.name,
            category,
            period,
            total_amount: input.total_amount,
            notes: input.notes,
            items,
            splits,
            created_by: input.created_by,
        })
    }
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct CreateBillInput {
    pub household_id: HouseholdId,
    pub bill_type_id: Option<BillTypeId>,
    #[garde(length(min = 1, max = 255))]
    pub name: String,
    pub category: String,
    pub period_start: time::Date,
    pub period_end: time::Date,
    pub total_amount: Money,
    pub notes: Option<String>,
    pub items: Vec<CreateBillItemInput>,
    pub splits: Option<Vec<CreateBillSplitInput>>,
    pub created_by: MemberId,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct CreateBillItemInput {
    #[garde(length(min = 1, max = 500))]
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Money,
    pub category: Option<String>,
    pub split_method: Option<String>,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct CreateBillSplitInput {
    pub member_id: MemberId,
    #[garde(range(min = 0, max = 10000))]
    pub weight_bps: u32,
    pub is_custom: bool,
}
