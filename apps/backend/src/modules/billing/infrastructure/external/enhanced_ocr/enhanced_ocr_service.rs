use crate::modules::billing::domain::services::{
    EnhancedOcrResult, EnhancedOcrService, NemotronVisionClient, OcrCache, OcrError, OcrService,
};
use crate::modules::billing::domain::value_objects::OcrResult;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

pub struct EnhancedOcrServiceImpl<T, V, C>
where
    T: OcrService,
    V: NemotronVisionClient,
    C: OcrCache,
{
    inner: EnhancedOcrService<T, V, C>,
}

impl<T, V, C> EnhancedOcrServiceImpl<T, V, C>
where
    T: OcrService,
    V: NemotronVisionClient,
    C: OcrCache,
{
    pub fn new(
        tesseract: T,
        nemotron: V,
        cache: C,
        confidence_threshold: f32,
        ocr_weight: f32,
        nemotron_weight: f32,
        auto_create_threshold: f32,
    ) -> Self {
        Self {
            inner: EnhancedOcrService::new(
                tesseract,
                nemotron,
                cache,
                confidence_threshold,
                ocr_weight,
                nemotron_weight,
                auto_create_threshold,
            ),
        }
    }
}

#[async_trait]
impl<T, V, C> OcrService for EnhancedOcrServiceImpl<T, V, C>
where
    T: OcrService,
    V: NemotronVisionClient,
    C: OcrCache,
{
    async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        let result = self.inner.process_with_enhancement(image_bytes).await?;
        Ok(result.ocr_result)
    }

    async fn process_pdf(&self, pdf_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        // For PDF, we'd need to convert to images first
        // For now, delegate to tesseract
        self.inner.tesseract().process_pdf(pdf_bytes).await
    }

    fn supported_formats(&self) -> Vec<String> {
        self.inner.tesseract().supported_formats()
    }
}

impl<T, V, C> EnhancedOcrServiceImpl<T, V, C>
where
    T: OcrService,
    V: NemotronVisionClient,
    C: OcrCache,
{
    pub async fn process_with_enhancement(
        &self,
        image_bytes: &[u8],
    ) -> Result<EnhancedOcrResult, OcrError> {
        self.inner.process_with_enhancement(image_bytes).await
    }
}

// Configuration for the enhanced OCR service
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnhancedOcrConfig {
    pub confidence_threshold: f32,
    pub ocr_weight: f32,
    pub nemotron_weight: f32,
    pub auto_create_threshold: f32,
    pub cache_ttl_hours: u64,
}

impl Default for EnhancedOcrConfig {
    fn default() -> Self {
        Self {
            confidence_threshold: 0.85,
            ocr_weight: 0.4,
            nemotron_weight: 0.6,
            auto_create_threshold: 0.90,
            cache_ttl_hours: 24,
        }
    }
}
