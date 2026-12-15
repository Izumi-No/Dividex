use crate::modules::billing::domain::errors::BillingError;
use crate::modules::billing::domain::repositories::BillRepositoryError;
use crate::modules::billing::domain::services::OcrError;
use crate::modules::household::domain::repositories::HouseholdRepositoryError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApplicationError {
    #[error("bill not found")]
    NotFound,

    #[error("bill item not found")]
    ItemNotFound,

    #[error("bill split not found")]
    SplitNotFound,

    #[error("bill type not found")]
    BillTypeNotFound,

    #[error("household not found")]
    HouseholdNotFound,

    #[error("member not found")]
    MemberNotFound,

    #[error("member already exists in household")]
    MemberAlreadyExists,

    #[error("cannot remove last admin member")]
    LastAdmin,

    #[error("validation error: {0}")]
    Validation(String),

    #[error("OCR confidence too low: {0}")]
    OcrConfidenceTooLow(f32),

    #[error("OCR processing failed: {0}")]
    OcrProcessingFailed(String),

    #[error("bill not editable in current status: {0}")]
    BillNotEditable(String),

    #[error("repository error: {0}")]
    Repository(#[from] BillRepositoryError),

    #[error("household repository error: {0}")]
    HouseholdRepository(#[from] HouseholdRepositoryError),

    #[error("domain error: {0}")]
    Domain(BillingError),

    #[error("OCR error: {0}")]
    Ocr(OcrError),

    #[error("event publish error: {0}")]
    EventPublish(#[from] crate::modules::billing::application::ports::EventPublishError),

    #[error("internal error: {0}")]
    Internal(String),
}

impl From<BillingError> for ApplicationError {
    fn from(err: BillingError) -> Self {
        match err {
            BillingError::BillNotFound => ApplicationError::NotFound,
            BillingError::ItemNotFound => ApplicationError::ItemNotFound,
            BillingError::SplitNotFound => ApplicationError::SplitNotFound,
            BillingError::BillTypeNotFound => ApplicationError::BillTypeNotFound,
            BillingError::OcrConfidenceTooLow(c) => ApplicationError::OcrConfidenceTooLow(c),
            BillingError::OcrProcessingFailed(msg) => ApplicationError::OcrProcessingFailed(msg),
            BillingError::BillNotEditable(status) => {
                ApplicationError::BillNotEditable(status.to_string())
            }
            _ => ApplicationError::Domain(err),
        }
    }
}

impl From<OcrError> for ApplicationError {
    fn from(err: OcrError) -> Self {
        ApplicationError::Ocr(err)
    }
}

impl From<garde::Errors> for ApplicationError {
    fn from(report: garde::Errors) -> Self {
        ApplicationError::Validation(report.to_string())
    }
}
