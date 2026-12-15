use crate::modules::identity::application::dtos::input::RegisterInput;
use crate::modules::identity::application::errors::ApplicationError;
use crate::modules::identity::application::ports::PasswordHasher;
use crate::modules::identity::domain::{Email, PasswordHash, Role};

#[derive(Debug, Clone)]
pub struct RegisterUser {
    pub email: Email,
    pub password_hash: PasswordHash,
    pub role: Role,
}

impl RegisterUser {
    pub async fn try_from_input(
        input: RegisterInput,
        hasher: &impl PasswordHasher,
    ) -> Result<Self, ApplicationError> {
        let email = input.email.parse()?;
        let password =
            crate::modules::identity::domain::PlainPassword::try_from(input.password.as_str())?;
        let password_hash = hasher.hash(&password).await?;
        let role = Role::default();

        Ok(Self {
            email,
            password_hash,
            role,
        })
    }
}
