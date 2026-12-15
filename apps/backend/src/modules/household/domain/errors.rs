use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum HouseholdError {
    #[error("household not found")]
    NotFound,

    #[error("member not found")]
    MemberNotFound,

    #[error("member already exists in household")]
    MemberAlreadyExists,

    #[error("cannot remove last admin member")]
    LastAdmin,

    #[error("household name cannot be empty")]
    EmptyName,

    #[error(transparent)]
    HouseholdId(#[from] HouseholdIdError),

    #[error(transparent)]
    MemberId(#[from] MemberIdError),

    #[error(transparent)]
    Money(#[from] MoneyError),

    #[error(transparent)]
    Weight(#[from] WeightError),

    #[error(transparent)]
    Period(#[from] PeriodError),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum HouseholdIdError {
    #[error("invalid UUID format: {0}")]
    InvalidUuid(#[from] uuid::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum MemberIdError {
    #[error("invalid UUID format: {0}")]
    InvalidUuid(#[from] uuid::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum MoneyError {
    #[error("invalid money format")]
    InvalidFormat,

    #[error("arithmetic overflow")]
    Overflow,

    #[error("arithmetic underflow")]
    Underflow,

    #[error("empty weights for split")]
    EmptyWeights,

    #[error("weights must sum to 10000, got {total}")]
    InvalidWeightSum { total: u32 },
}

#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum WeightError {
    #[error("invalid weight format")]
    InvalidFormat,

    #[error("weight exceeds maximum {max}, got {given}")]
    ExceedsMaximum { max: u32, given: u32 },

    #[error("invalid percentage: {given}")]
    InvalidPercentage { given: f64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum PeriodError {
    #[error("invalid period format, expected YYYY-MM")]
    InvalidFormat,

    #[error("period start {start} is after end {end}")]
    StartAfterEnd { start: time::Date, end: time::Date },

    #[error("invalid month: {month}")]
    InvalidMonth { month: u8 },

    #[error("invalid date: {year}-{month}")]
    InvalidDate { year: i32, month: u8 },
}
