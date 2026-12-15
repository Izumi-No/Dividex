use crate::modules::household::domain::value_objects::{HouseholdId, MemberId, Weight};
use crate::modules::identity::domain::value_objects::UserId;
use crate::modules::household::application::errors::ApplicationError;

#[derive(Debug, Clone)]
pub struct UpdateMemberWeightCommand {
    pub household_id: HouseholdId,
    pub member_id: MemberId,
    pub weight: Weight,
    pub updated_by: UserId,
}

impl UpdateMemberWeightCommand {
    pub fn try_from_input(
        household_id: HouseholdId,
        member_id: MemberId,
        weight_bps: u32,
        updated_by: UserId,
    ) -> Result<Self, ApplicationError> {
        let weight = Weight::from_basis_points(weight_bps)
            .map_err(|e| ApplicationError::Validation(e.to_string()))?;

        Ok(Self {
            household_id,
            member_id,
            weight,
            updated_by,
        })
    }
}
