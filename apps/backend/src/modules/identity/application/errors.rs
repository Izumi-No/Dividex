use super::ports::{EventPublishError, PasswordHashError, UserRepositoryError};
use crate::modules::identity::domain::{
    EmailError, IdentityError, PasswordError, SessionIdError, UserIdError,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApplicationError {
    #[error("user already exists")]
    UserAlreadyExists,

    #[error("invalid credentials")]
    InvalidCredentials,

    #[error("user not found")]
    UserNotFound,

    #[error("session not found")]
    SessionNotFound,

    #[error("session expired")]
    SessionExpired,

    #[error("cannot demote or remove the last admin")]
    LastAdmin,

    #[error("invalid token")]
    InvalidToken,

    #[error("repository error: {0}")]
    Repository(#[from] UserRepositoryError),

    #[error("password hashing error: {0}")]
    PasswordHash(#[from] PasswordHashError),

    #[error("event publish error: {0}")]
    EventPublish(#[from] EventPublishError),

    #[error("domain error: {0}")]
    Domain(#[from] IdentityError),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("internal error: {0}")]
    Internal(String),
}

impl From<EmailError> for ApplicationError {
    fn from(err: EmailError) -> Self {
        ApplicationError::Validation(err.to_string())
    }
}

impl From<PasswordError> for ApplicationError {
    fn from(err: PasswordError) -> Self {
        ApplicationError::Validation(err.to_string())
    }
}

impl From<UserIdError> for ApplicationError {
    fn from(err: UserIdError) -> Self {
        ApplicationError::Validation(err.to_string())
    }
}

impl From<SessionIdError> for ApplicationError {
    fn from(err: SessionIdError) -> Self {
        ApplicationError::Validation(err.to_string())
    }
}
