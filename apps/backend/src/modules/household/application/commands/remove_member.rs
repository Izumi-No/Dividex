use crate::modules::household::application::errors::ApplicationError;
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId};
use crate::modules::identity::domain::value_objects::UserId;

#[derive(Debug, Clone)]
pub struct RemoveMemberCommand {
    pub household_id: HouseholdId,
    pub member_id: MemberId,
    pub removed_by: UserId,
}

impl RemoveMemberCommand {
    pub fn try_from_input(
        household_id: HouseholdId,
        member_id: MemberId,
        removed_by: UserId,
    ) -> Result<Self, ApplicationError> {
        Ok(Self {
            household_id,
            member_id,
            removed_by,
        })
    }
}
