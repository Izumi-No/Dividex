use crate::modules::identity::application::dtos::input::LoginInput;
use crate::modules::identity::domain::{Email, PlainPassword};

#[derive(Debug, Clone)]
pub struct Login {
    pub email: Email,
    pub password: PlainPassword,
}

impl Login {
    pub fn try_from_input(
        input: LoginInput,
    ) -> Result<Self, crate::modules::identity::domain::errors::IdentityError> {
        let email = input.email.parse()?;
        let password = PlainPassword::try_from(input.password.as_str())?;

        Ok(Self { email, password })
    }
}
