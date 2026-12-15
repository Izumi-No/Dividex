use crate::modules::identity::application::dtos::input::RevokeInput;
use crate::modules::identity::domain::SessionId;

#[derive(Debug, Clone)]
pub struct RevokeSession {
    pub session_id: SessionId,
}

impl RevokeSession {
    pub fn try_from_input(
        input: RevokeInput,
    ) -> Result<Self, crate::modules::identity::domain::errors::IdentityError> {
        let session_id = input.session_id.parse()?;

        Ok(Self { session_id })
    }
}
