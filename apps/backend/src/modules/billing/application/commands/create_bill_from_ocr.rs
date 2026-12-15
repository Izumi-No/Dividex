use crate::modules::billing::application::errors::ApplicationError;
use crate::modules::billing::domain::services::OcrService;
use crate::modules::billing::domain::value_objects::OcrResult;
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId};
use garde::Validate;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct CreateBillFromOCRCommand {
    pub household_id: HouseholdId,
    pub ocr_result: OcrResult,
    pub created_by: MemberId,
    pub member_hints: HashMap<String, MemberId>,
}

impl CreateBillFromOCRCommand {
    pub async fn try_from_input(
        input: CreateBillFromOCRInput,
        ocr_service: &dyn OcrService,
    ) -> Result<Self, ApplicationError> {
        input.validate(&())?;

        // 1. Process OCR
        let ocr_result = match input.source {
            OcrInputSource::Image(bytes) => ocr_service.process_image(&bytes).await?,
            OcrInputSource::Pdf(bytes) => ocr_service.process_pdf(&bytes).await?,
        };

        // 2. Validate confidence threshold
        if ocr_result.confidence < 0.7 {
            return Err(ApplicationError::OcrConfidenceTooLow(ocr_result.confidence));
        }

        Ok(Self {
            household_id: input.household_id,
            ocr_result,
            created_by: input.created_by,
            member_hints: input.member_hints,
        })
    }
}

#[derive(Debug, Clone)]
pub enum OcrInputSource {
    Image(Vec<u8>),
    Pdf(Vec<u8>),
}

#[derive(Debug, Clone, Validate)]
pub struct CreateBillFromOCRInput {
    pub household_id: HouseholdId,
    pub source: OcrInputSource,
    pub created_by: MemberId,
    pub member_hints: HashMap<String, MemberId>,
}
