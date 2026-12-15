use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum IdentityError {
    #[error("invalid email format")]
    InvalidEmail,

    #[error("password must be at least {min} characters")]
    WeakPassword { min: usize },

    #[error("cannot demote or remove the last admin")]
    LastAdmin,

    #[error("session already revoked")]
    SessionAlreadyRevoked,

    #[error(transparent)]
    Email(#[from] EmailError),

    #[error(transparent)]
    Password(#[from] PasswordError),

    #[error(transparent)]
    UserId(#[from] UserIdError),

    #[error(transparent)]
    SessionId(#[from] SessionIdError),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum UserIdError {
    #[error("invalid UUID format: {0}")]
    InvalidUuid(#[from] uuid::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum SessionIdError {
    #[error("invalid UUID format: {0}")]
    InvalidUuid(#[from] uuid::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum EmailError {
    #[error("invalid email format")]
    InvalidFormat,

    #[error("email domain cannot start with a dot")]
    DomainStartsWithDot,

    #[error("email domain cannot end with a dot")]
    DomainEndsWithDot,

    #[error("email domain cannot contain consecutive dots")]
    DomainConsecutiveDots,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum PasswordError {
    #[error("password must be at least {min} characters")]
    TooShort { min: usize },

    #[error("password cannot be empty")]
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum RefreshSessionError {
    #[error("session already revoked")]
    AlreadyRevoked,

    #[error("session has expired")]
    Expired,

    #[error("invalid token hash")]
    InvalidTokenHash,
}
