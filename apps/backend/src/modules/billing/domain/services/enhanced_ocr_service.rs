use crate::modules::billing::domain::services::{OcrError, OcrService};
use crate::modules::billing::domain::value_objects::{OcrItem, OcrResult};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;

/// Enhanced OCR service that combines Tesseract + Nemotron Vision with confidence gating
/// and Valkey caching
pub struct EnhancedOcrService<T: OcrService, V: NemotronVisionClient, C: OcrCache> {
    tesseract: T,
    nemotron: V,
    cache: C,
    confidence_threshold: f32,
    ocr_weight: f32,
    nemotron_weight: f32,
    auto_create_threshold: f32,
}

impl<T, V, C> EnhancedOcrService<T, V, C>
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
            tesseract,
            nemotron,
            cache,
            confidence_threshold,
            ocr_weight,
            nemotron_weight,
            auto_create_threshold,
        }
    }

    /// Access the underlying OCR engine (e.g. for PDF support).
    pub fn tesseract(&self) -> &T {
        &self.tesseract
    }

    /// Process image with confidence-gated LLM enhancement
    pub async fn process_with_enhancement(
        &self,
        image_bytes: &[u8],
    ) -> Result<EnhancedOcrResult, OcrError> {
        // 1. Check cache first
        let cache_key = self.cache_key(image_bytes);
        if let Some(cached) = self.cache.get(&cache_key).await? {
            return Ok(cached);
        }

        // 2. Run Tesseract OCR
        let tesseract_result = self.tesseract.process_image(image_bytes).await?;

        // 3. Determine if Nemotron should be invoked
        let should_use_nemotron = self.should_invoke_nemotron(&tesseract_result);

        let final_result = if should_use_nemotron {
            // 4. Run Nemotron Vision
            let nemotron_result = self.nemotron.process_image(image_bytes).await?;

            // 5. Merge results with weighted confidence
            self.merge_results(tesseract_result.clone(), nemotron_result)?
        } else {
            // Use Tesseract result only - clone to avoid move issues
            let tesseract_clone = tesseract_result.clone();
            EnhancedOcrResult {
                ocr_result: tesseract_clone,
                used_nemotron: false,
                final_confidence: tesseract_result.confidence,
                needs_review: tesseract_result.confidence < self.auto_create_threshold,
            }
        };

        // 6. Cache the result
        self.cache
            .set(&cache_key, &final_result, Duration::from_secs(24 * 3600))
            .await?;

        Ok(final_result)
    }

    fn should_invoke_nemotron(&self, tesseract_result: &OcrResult) -> bool {
        // Invoke Nemotron if:
        // - Tesseract confidence below threshold
        // - Brazilian fiscal document detected
        tesseract_result.confidence < self.confidence_threshold
            || tesseract_result.is_brazilian_fiscal_document()
    }

    fn merge_results(
        &self,
        tesseract: OcrResult,
        nemotron: OcrResult,
    ) -> Result<EnhancedOcrResult, OcrError> {
        // Weighted merge: OCR 0.4 + Nemotron 0.6
        let final_confidence =
            tesseract.confidence * self.ocr_weight + nemotron.confidence * self.nemotron_weight;

        // Merge items (prefer Nemotron for item details if higher confidence)
        let merged_items = self.merge_items(tesseract.items, nemotron.items);

        // Use Nemotron's merchant/total if confidence higher
        let merchant_name = if nemotron.confidence > tesseract.confidence {
            nemotron.merchant_name.or(tesseract.merchant_name)
        } else {
            tesseract.merchant_name.or(nemotron.merchant_name)
        };

        let total_amount = if nemotron.confidence > tesseract.confidence {
            nemotron.total_amount
        } else {
            tesseract.total_amount
        };

        let category_hint = if nemotron.confidence > tesseract.confidence {
            nemotron.category_hint.or(tesseract.category_hint)
        } else {
            tesseract.category_hint.or(nemotron.category_hint)
        };

        let merged = OcrResult {
            document_number: nemotron.document_number.or(tesseract.document_number),
            merchant_name,
            issue_date: nemotron.issue_date.or(tesseract.issue_date),
            due_date: nemotron.due_date.or(tesseract.due_date),
            total_amount,
            items: merged_items,
            category_hint,
            confidence: final_confidence,
            raw_text: nemotron.raw_text.or(tesseract.raw_text),
        };

        Ok(EnhancedOcrResult {
            ocr_result: merged,
            used_nemotron: true,
            final_confidence,
            needs_review: final_confidence < self.auto_create_threshold,
        })
    }

    fn merge_items(
        &self,
        tesseract_items: Vec<OcrItem>,
        nemotron_items: Vec<OcrItem>,
    ) -> Vec<OcrItem> {
        // Simple merge: use Nemotron items if available and confident, else Tesseract
        if nemotron_items.is_empty() {
            return tesseract_items;
        }
        nemotron_items
    }

    fn cache_key(&self, image_bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(image_bytes);
        format!("ocr:result:{:x}", hasher.finalize())
    }
}

/// Result of enhanced OCR processing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnhancedOcrResult {
    pub ocr_result: OcrResult,
    pub used_nemotron: bool,
    pub final_confidence: f32,
    pub needs_review: bool,
}

/// Port for Nemotron Vision client
#[async_trait]
pub trait NemotronVisionClient: Send + Sync {
    async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError>;
    async fn process_pdf(&self, pdf_bytes: &[u8]) -> Result<OcrResult, OcrError>;
}

#[async_trait]
impl<T: NemotronVisionClient + ?Sized> NemotronVisionClient for std::sync::Arc<T> {
    async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        (**self).process_image(image_bytes).await
    }
    async fn process_pdf(&self, pdf_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        (**self).process_pdf(pdf_bytes).await
    }
}

/// Port for OCR result caching
#[async_trait]
pub trait OcrCache: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<EnhancedOcrResult>, OcrError>;
    async fn set(
        &self,
        key: &str,
        value: &EnhancedOcrResult,
        ttl: Duration,
    ) -> Result<(), OcrError>;
}

#[async_trait]
impl<T: OcrCache + ?Sized> OcrCache for std::sync::Arc<T> {
    async fn get(&self, key: &str) -> Result<Option<EnhancedOcrResult>, OcrError> {
        (**self).get(key).await
    }
    async fn set(
        &self,
        key: &str,
        value: &EnhancedOcrResult,
        ttl: Duration,
    ) -> Result<(), OcrError> {
        (**self).set(key, value, ttl).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::billing::domain::value_objects::{
        BillCategory, ItemCategory, OcrItem, OcrResult,
    };
    use crate::modules::household::domain::value_objects::Money;
    use rust_decimal::Decimal;

    struct MockTesseract;
    #[async_trait]
    impl OcrService for MockTesseract {
        async fn process_image(&self, _: &[u8]) -> Result<OcrResult, OcrError> {
            Ok(OcrResult {
                document_number: None,
                merchant_name: Some("Mercado João".to_string()),
                issue_date: None,
                due_date: None,
                total_amount: Money::from_cents(10000),
                items: vec![OcrItem {
                    description: "Arroz 5kg".to_string(),
                    quantity: Some(Decimal::ONE),
                    unit_price: Some(Money::from_cents(2500)),
                    total_price: Money::from_cents(2500),
                    category_hint: Some(ItemCategory::Food),
                }],
                category_hint: Some(BillCategory::Market),
                confidence: 0.75,
                raw_text: None,
            })
        }
        async fn process_pdf(&self, _: &[u8]) -> Result<OcrResult, OcrError> {
            unimplemented!()
        }
        fn supported_formats(&self) -> Vec<String> {
            vec!["image/png".to_string()]
        }
    }

    struct MockNemotron;
    #[async_trait]
    impl NemotronVisionClient for MockNemotron {
        async fn process_image(&self, _: &[u8]) -> Result<OcrResult, OcrError> {
            Ok(OcrResult {
                document_number: None,
                merchant_name: Some("Mercado João".to_string()),
                issue_date: None,
                due_date: None,
                total_amount: Money::from_cents(10000),
                items: vec![OcrItem {
                    description: "Arroz 5kg Tipo 1".to_string(),
                    quantity: Some(Decimal::ONE),
                    unit_price: Some(Money::from_cents(2500)),
                    total_price: Money::from_cents(2500),
                    category_hint: Some(ItemCategory::Food),
                }],
                category_hint: Some(BillCategory::Market),
                confidence: 0.95,
                raw_text: None,
            })
        }
        async fn process_pdf(&self, _: &[u8]) -> Result<OcrResult, OcrError> {
            unimplemented!()
        }
    }

    struct MockCache;
    #[async_trait]
    impl OcrCache for MockCache {
        async fn get(&self, _: &str) -> Result<Option<EnhancedOcrResult>, OcrError> {
            Ok(None)
        }
        async fn set(&self, _: &str, _: &EnhancedOcrResult, _: Duration) -> Result<(), OcrError> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn enhanced_ocr_uses_nemotron_when_low_confidence() {
        let service = EnhancedOcrService::new(
            MockTesseract,
            MockNemotron,
            MockCache,
            0.85, // confidence threshold
            0.4,  // OCR weight
            0.6,  // Nemotron weight
            0.90, // auto-create threshold
        );

        let result = service.process_with_enhancement(b"test").await.unwrap();
        assert!(result.used_nemotron);
        assert!(result.final_confidence > 0.85);
    }

    #[tokio::test]
    async fn enhanced_ocr_skips_nemotron_when_high_confidence() {
        struct HighConfTesseract;
        #[async_trait]
        impl OcrService for HighConfTesseract {
            async fn process_image(&self, _: &[u8]) -> Result<OcrResult, OcrError> {
                Ok(OcrResult {
                    document_number: None,
                    merchant_name: Some("Mercado".to_string()),
                    issue_date: None,
                    due_date: None,
                    total_amount: Money::from_cents(10000),
                    items: vec![],
                    category_hint: Some(BillCategory::Market),
                    confidence: 0.95,
                    raw_text: None,
                })
            }
            async fn process_pdf(&self, _: &[u8]) -> Result<OcrResult, OcrError> {
                unimplemented!()
            }
            fn supported_formats(&self) -> Vec<String> {
                vec![]
            }
        }

        let service = EnhancedOcrService::new(
            HighConfTesseract,
            MockNemotron,
            MockCache,
            0.85,
            0.4,
            0.6,
            0.90,
        );

        let result = service.process_with_enhancement(b"test").await.unwrap();
        assert!(!result.used_nemotron);
    }
}
