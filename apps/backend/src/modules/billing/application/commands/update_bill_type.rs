use crate::modules::billing::application::errors::ApplicationError;
use crate::modules::billing::domain::aggregates::RecurrenceRule;
use crate::modules::billing::domain::value_objects::{BillCategory, BillTypeId};

#[derive(Debug, Clone)]
pub struct UpdateBillTypeCommand {
    pub bill_type_id: BillTypeId,
    pub name: String,
    pub category: BillCategory,
    pub recurrence: Option<RecurrenceRule>,
}

impl UpdateBillTypeCommand {
    pub fn try_from_input(
        bill_type_id: BillTypeId,
        name: String,
        category: String,
        recurrence: Option<RecurrenceRule>,
    ) -> Result<Self, ApplicationError> {
        if name.trim().is_empty() {
            return Err(ApplicationError::Validation(
                "Bill type name cannot be empty".to_string(),
            ));
        }

        let category = category
            .parse()
            .map_err(|_| ApplicationError::Validation("Invalid bill category".to_string()))?;

        Ok(Self {
            bill_type_id,
            name: name.trim().to_string(),
            category,
            recurrence,
        })
    }
}
