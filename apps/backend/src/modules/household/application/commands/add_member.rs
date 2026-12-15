use crate::modules::household::application::errors::ApplicationError;
use crate::modules::household::domain::value_objects::{HouseholdId, Weight};
use crate::modules::identity::domain::value_objects::UserId;

#[derive(Debug, Clone)]
pub struct AddMemberCommand {
    pub household_id: HouseholdId,
    pub user_id: UserId,
    pub name: String,
    pub weight: Weight,
    pub is_admin: bool,
    pub added_by: UserId,
}

impl AddMemberCommand {
    pub fn try_from_input(
        household_id: HouseholdId,
        user_id: UserId,
        name: String,
        weight_bps: u32,
        is_admin: bool,
        added_by: UserId,
    ) -> Result<Self, ApplicationError> {
        let weight = Weight::from_basis_points(weight_bps)
            .map_err(|e| ApplicationError::Validation(e.to_string()))?;

        if name.trim().is_empty() {
            return Err(ApplicationError::Validation(
                "Member name cannot be empty".to_string(),
            ));
        }

        Ok(Self {
            household_id,
            user_id,
            name: name.trim().to_string(),
            weight,
            is_admin,
            added_by,
        })
    }
}
