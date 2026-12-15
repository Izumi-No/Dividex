use crate::modules::household::application::errors::ApplicationError;
use crate::modules::identity::domain::value_objects::UserId;

#[derive(Debug, Clone)]
pub struct CreateHouseholdCommand {
    pub name: String,
    pub created_by: UserId,
}

impl CreateHouseholdCommand {
    pub fn try_from_input(name: String, created_by: UserId) -> Result<Self, ApplicationError> {
        if name.trim().is_empty() {
            return Err(ApplicationError::Validation(
                "Household name cannot be empty".to_string(),
            ));
        }

        Ok(Self {
            name: name.trim().to_string(),
            created_by,
        })
    }
}
