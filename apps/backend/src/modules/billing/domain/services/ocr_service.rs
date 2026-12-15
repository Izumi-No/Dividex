use crate::modules::billing::domain::value_objects::OcrResult;
use async_trait::async_trait;

#[async_trait]
pub trait OcrService: Send + Sync {
    async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError>;
    async fn process_pdf(&self, pdf_bytes: &[u8]) -> Result<OcrResult, OcrError>;
    fn supported_formats(&self) -> Vec<String>;
}

#[async_trait]
impl<T: OcrService + ?Sized> OcrService for std::sync::Arc<T> {
    async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        (**self).process_image(image_bytes).await
    }
    async fn process_pdf(&self, pdf_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        (**self).process_pdf(pdf_bytes).await
    }
    fn supported_formats(&self) -> Vec<String> {
        (**self).supported_formats()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum OcrError {
    #[error("unsupported format: {0}")]
    UnsupportedFormat(String),
    #[error("processing failed: {0}")]
    ProcessingFailed(String),
    #[error("low confidence: {0}")]
    LowConfidence(f32),
}
