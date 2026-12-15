use crate::modules::billing::domain::value_objects::BillStatus;
use crate::modules::household::domain::errors::{
    HouseholdError, MoneyError, PeriodError, WeightError,
};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum BillingError {
    #[error("bill not found")]
    BillNotFound,

    #[error("bill item not found")]
    ItemNotFound,

    #[error("bill split not found")]
    SplitNotFound,

    #[error("bill type not found")]
    BillTypeNotFound,

    #[error("invalid quantity")]
    InvalidQuantity,

    #[error("invalid weight sum: must be 10000")]
    InvalidWeightSum,

    #[error("no splits provided")]
    NoSplits,

    #[error("split amount mismatch")]
    SplitAmountMismatch,

    #[error("item split amount mismatch")]
    ItemSplitAmountMismatch,

    #[error("items total mismatch")]
    ItemsTotalMismatch,

    #[error("invalid split method for item")]
    InvalidSplitMethodForItem,

    #[error("bill not editable (status: {0})")]
    BillNotEditable(BillStatus),

    #[error("bill already confirmed")]
    BillAlreadyConfirmed,

    #[error("bill already settled")]
    BillAlreadySettled,

    #[error("bill not confirmed")]
    BillNotConfirmed,

    #[error("OCR confidence too low: {0}")]
    OcrConfidenceTooLow(f32),

    #[error("OCR processing failed: {0}")]
    OcrProcessingFailed(String),

    #[error(transparent)]
    Household(#[from] HouseholdError),

    #[error(transparent)]
    Money(#[from] MoneyError),

    #[error(transparent)]
    Weight(#[from] WeightError),

    #[error(transparent)]
    Period(#[from] PeriodError),

    #[error("invalid bill category")]
    InvalidBillCategory,

    #[error("invalid split method")]
    InvalidSplitMethod,

    #[error("invalid bill status")]
    InvalidBillStatus,

    #[error("invalid item category")]
    InvalidItemCategory,
}

/// Error for BillId value object
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum BillIdError {
    #[error("invalid UUID for BillId: {0}")]
    InvalidUuid(#[from] uuid::Error),
}

/// Error for BillItemId value object
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum BillItemIdError {
    #[error("invalid UUID for BillItemId: {0}")]
    InvalidUuid(#[from] uuid::Error),
}

/// Error for BillSplitId value object
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum BillSplitIdError {
    #[error("invalid UUID for BillSplitId: {0}")]
    InvalidUuid(#[from] uuid::Error),
}

/// Error for BillTypeId value object
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum BillTypeIdError {
    #[error("invalid UUID for BillTypeId: {0}")]
    InvalidUuid(#[from] uuid::Error),
}

/// Error for BillItemSplitId value object
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum BillItemSplitIdError {
    #[error("invalid UUID for BillItemSplitId: {0}")]
    InvalidUuid(#[from] uuid::Error),
}
