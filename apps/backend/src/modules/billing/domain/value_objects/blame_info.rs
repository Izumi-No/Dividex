use crate::modules::household::domain::value_objects::MemberId;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlameInfo {
    inserted_by: MemberId,
    inserted_at: OffsetDateTime,
    source: InsertionSource,
    ocr_metadata: Option<OcrMetadata>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InsertionSource {
    Manual,
    OCR,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrMetadata {
    pub provider: String,
    pub confidence: f32,
    pub raw_text: Option<String>,
    pub document_type: Option<String>,
}

impl BlameInfo {
    pub fn new_manual(inserted_by: MemberId) -> Self {
        Self {
            inserted_by,
            inserted_at: OffsetDateTime::now_utc(),
            source: InsertionSource::Manual,
            ocr_metadata: None,
        }
    }

    pub fn new_ocr(inserted_by: MemberId, metadata: OcrMetadata) -> Self {
        Self {
            inserted_by,
            inserted_at: OffsetDateTime::now_utc(),
            source: InsertionSource::OCR,
            ocr_metadata: Some(metadata),
        }
    }

    pub fn inserted_by(&self) -> MemberId {
        self.inserted_by
    }

    pub fn inserted_at(&self) -> OffsetDateTime {
        self.inserted_at
    }

    pub fn source(&self) -> InsertionSource {
        self.source
    }

    pub fn ocr_metadata(&self) -> Option<&OcrMetadata> {
        self.ocr_metadata.as_ref()
    }
}
