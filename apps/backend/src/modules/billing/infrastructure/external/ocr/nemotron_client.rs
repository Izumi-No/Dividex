use crate::modules::billing::domain::services::{NemotronVisionClient, OcrError};
use crate::modules::billing::domain::value_objects::{OcrItem, OcrResult};
use crate::modules::household::domain::value_objects::Money;
use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose};
use reqwest::Client;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct NemotronVisionClientImpl {
    client: Client,
    base_url: String,
    api_key: String,
    model: String,
}

impl NemotronVisionClientImpl {
    pub fn new(base_url: String, api_key: String, model: String) -> Self {
        Self {
            client: Client::builder()
                .timeout(Duration::from_secs(120))
                .build()
                .expect("Failed to create HTTP client"),
            base_url,
            api_key,
            model,
        }
    }
}

#[async_trait]
impl NemotronVisionClient for NemotronVisionClientImpl {
    async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        let base64_image = general_purpose::STANDARD.encode(image_bytes);

        let request = NemotronRequest {
            model: self.model.clone(),
            messages: vec![NemotronMessage {
                role: "user".to_string(),
                content: vec![
                    NemotronContent::Text {
                        text: r#"Extract structured data from this Brazilian fiscal document (nota fiscal/receipt). Return JSON with:
{
  "document_number": "chave de acesso (44 digits) or null",
  "merchant_name": "store/utility name or null",
  "issue_date": "YYYY-MM-DD or null",
  "due_date": "YYYY-MM-DD or null",
  "total_amount_cents": 123456,
  "items": [
    {
      "description": "item description",
      "quantity": 1.0,
      "unit_price_cents": 2590,
      "total_price_cents": 2590,
      "category": "Food|Beverage|Cleaning|Hygiene|Fuel|Medicine|Pet|Baby|Other"
    }
  ],
  "category": "UtilityWater|UtilityElectricity|UtilityPipedGas|Market|Fuel|Provisions|TaxIPTU|TaxOther|GasCanister|Other",
  "confidence": 0.95
}"#.to_string(),
                    },
                    NemotronContent::ImageUrl {
                        image_url: NemotronImageUrl {
                            url: format!("data:image/png;base64,{}", base64_image),
                        },
                    },
                ],
            }],
            temperature: 0.1,
            max_tokens: 4096,
            response_format: Some(NemotronResponseFormat {
                type_: "json_object".to_string(),
            }),
        };

        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| OcrError::ProcessingFailed(format!("HTTP error: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            return Err(OcrError::ProcessingFailed(format!(
                "Nemotron API error {}: {}",
                status, error_text
            )));
        }

        let nemotron_response: NemotronResponse = response
            .json()
            .await
            .map_err(|e| OcrError::ProcessingFailed(format!("JSON decode error: {}", e)))?;

        let content = nemotron_response
            .choices
            .first()
            .and_then(|c| c.message.content.as_ref())
            .ok_or_else(|| OcrError::ProcessingFailed("Empty response".to_string()))?;

        let parsed: NemotronOcrOutput = serde_json::from_str(content).map_err(|e| {
            OcrError::ProcessingFailed(format!("Failed to parse Nemotron output: {}", e))
        })?;

        Ok(self.convert_to_ocr_result(parsed))
    }

    async fn process_pdf(&self, _pdf_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        // For PDF, we'd need to convert to images first
        // For now, return error
        Err(OcrError::UnsupportedFormat(
            "PDF not directly supported".to_string(),
        ))
    }
}

impl NemotronVisionClientImpl {
    fn convert_to_ocr_result(&self, parsed: NemotronOcrOutput) -> OcrResult {
        let total_amount = Money::from_cents(parsed.total_amount_cents);

        let items = parsed
            .items
            .into_iter()
            .map(|item| OcrItem {
                description: item.description,
                quantity: Some(Decimal::try_from(item.quantity).unwrap_or(Decimal::ONE)),
                unit_price: Some(Money::from_cents(item.unit_price_cents)),
                total_price: Money::from_cents(item.total_price_cents),
                category_hint: item.category.and_then(|c| c.parse().ok()),
            })
            .collect();

        OcrResult {
            document_number: parsed.document_number,
            merchant_name: parsed.merchant_name,
            issue_date: parsed.issue_date.and_then(|d| {
                time::Date::parse(&d, &time::format_description::well_known::Iso8601::DEFAULT).ok()
            }),
            due_date: parsed.due_date.and_then(|d| {
                time::Date::parse(&d, &time::format_description::well_known::Iso8601::DEFAULT).ok()
            }),
            total_amount,
            items,
            category_hint: parsed.category.and_then(|c| c.parse().ok()),
            confidence: parsed.confidence,
            raw_text: None,
        }
    }
}

// Request/Response types for Nemotron API
#[derive(Debug, Serialize)]
struct NemotronRequest {
    model: String,
    messages: Vec<NemotronMessage>,
    temperature: f32,
    max_tokens: u32,
    response_format: Option<NemotronResponseFormat>,
}

#[derive(Debug, Serialize)]
struct NemotronMessage {
    role: String,
    content: Vec<NemotronContent>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type")]
enum NemotronContent {
    Text { text: String },
    ImageUrl { image_url: NemotronImageUrl },
}

#[derive(Debug, Serialize)]
struct NemotronImageUrl {
    url: String,
}

#[derive(Debug, Serialize)]
struct NemotronResponseFormat {
    #[serde(rename = "type")]
    type_: String,
}

#[derive(Debug, Deserialize)]
struct NemotronResponse {
    choices: Vec<NemotronChoice>,
}

#[derive(Debug, Deserialize)]
struct NemotronChoice {
    message: NemotronMessageResponse,
}

#[derive(Debug, Deserialize)]
struct NemotronMessageResponse {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NemotronOcrOutput {
    document_number: Option<String>,
    merchant_name: Option<String>,
    issue_date: Option<String>,
    due_date: Option<String>,
    total_amount_cents: i64,
    items: Vec<NemotronOcrItem>,
    category: Option<String>,
    confidence: f32,
}

#[derive(Debug, Deserialize)]
struct NemotronOcrItem {
    description: String,
    quantity: f64,
    unit_price_cents: i64,
    total_price_cents: i64,
    category: Option<String>,
}
