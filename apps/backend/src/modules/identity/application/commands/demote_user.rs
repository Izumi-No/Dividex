use crate::modules::identity::application::dtos::input::DemoteInput;
use crate::modules::identity::domain::UserId;

#[derive(Debug, Clone)]
pub struct DemoteUser {
    pub user_id: UserId,
    pub active_admins: usize,
}

impl DemoteUser {
    pub fn try_from_input(
        input: DemoteInput,
        active_admins: usize,
    ) -> Result<Self, crate::modules::identity::domain::errors::IdentityError> {
        let user_id = input.user_id.parse()?;

        Ok(Self {
            user_id,
            active_admins,
        })
    }
}
