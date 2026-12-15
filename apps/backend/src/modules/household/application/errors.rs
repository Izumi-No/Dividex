use crate::modules::household::domain::errors::HouseholdError;
use crate::modules::household::domain::repositories::HouseholdRepositoryError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApplicationError {
    #[error("household not found")]
    NotFound,

    #[error("member not found")]
    MemberNotFound,

    #[error("member already exists in household")]
    MemberAlreadyExists,

    #[error("cannot remove last admin member")]
    LastAdmin,

    #[error("validation error: {0}")]
    Validation(String),

    #[error("repository error: {0}")]
    Repository(#[from] HouseholdRepositoryError),

    #[error("domain error: {0}")]
    Domain(HouseholdError),

    #[error("event publish error: {0}")]
    EventPublish(#[from] crate::modules::household::application::ports::EventPublishError),

    #[error("internal error: {0}")]
    Internal(String),
}

impl From<HouseholdError> for ApplicationError {
    fn from(err: HouseholdError) -> Self {
        match err {
            HouseholdError::NotFound => ApplicationError::NotFound,
            HouseholdError::MemberNotFound => ApplicationError::MemberNotFound,
            HouseholdError::MemberAlreadyExists => ApplicationError::MemberAlreadyExists,
            HouseholdError::LastAdmin => ApplicationError::LastAdmin,
            HouseholdError::EmptyName => {
                ApplicationError::Validation("Household name cannot be empty".to_string())
            }
            _ => ApplicationError::Domain(err),
        }
    }
}
