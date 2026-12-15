use crate::modules::household::application::errors::ApplicationError;
use crate::modules::household::domain::value_objects::HouseholdId;

#[derive(Debug, Clone)]
pub struct UpdateHouseholdNameCommand {
    pub household_id: HouseholdId,
    pub name: String,
}

impl UpdateHouseholdNameCommand {
    pub fn try_from_input(
        household_id: HouseholdId,
        name: String,
    ) -> Result<Self, ApplicationError> {
        if name.trim().is_empty() {
            return Err(ApplicationError::Validation(
                "Household name cannot be empty".to_string(),
            ));
        }

        Ok(Self {
            household_id,
            name: name.trim().to_string(),
        })
    }
}
