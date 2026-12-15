use crate::modules::identity::application::dtos::input::ChangePasswordInput;
use crate::modules::identity::domain::{PlainPassword, UserId};

#[derive(Debug, Clone)]
pub struct ChangePassword {
    pub user_id: UserId,
    pub current_password: PlainPassword,
    pub new_password: PlainPassword,
}

impl ChangePassword {
    pub fn try_from_input(
        user_id: UserId,
        input: ChangePasswordInput,
    ) -> Result<Self, crate::modules::identity::domain::errors::IdentityError> {
        let current_password = PlainPassword::try_from(input.current_password.as_str())?;
        let new_password = PlainPassword::try_from(input.new_password.as_str())?;

        Ok(Self {
            user_id,
            current_password,
            new_password,
        })
    }
}
