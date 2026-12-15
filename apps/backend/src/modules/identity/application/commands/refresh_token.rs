use crate::modules::identity::application::dtos::input::RefreshInput;
use crate::modules::identity::domain::SessionId;

#[derive(Debug, Clone)]
pub struct RefreshToken {
    pub session_id: SessionId,
    pub refresh_token: String,
}

impl RefreshToken {
    pub fn try_from_input(
        input: RefreshInput,
    ) -> Result<Self, crate::modules::identity::domain::errors::IdentityError> {
        let session_id = input.session_id.parse()?;

        Ok(Self {
            session_id,
            refresh_token: input.refresh_token,
        })
    }
}
