use crate::modules::billing::domain::services::{OcrError, OcrService};
use crate::modules::billing::domain::value_objects::{BillCategory, OcrItem, OcrResult};
use crate::modules::household::domain::value_objects::Money;
use async_trait::async_trait;
use rust_decimal::Decimal;
use std::io::Write;
use std::process::Command;
use tempfile::NamedTempFile;

pub struct TesseractOcrService {
    language: String,
}

impl TesseractOcrService {
    pub fn new() -> Self {
        Self {
            language: "por".to_string(), // Portuguese
        }
    }

    pub fn with_language(language: String) -> Self {
        Self { language }
    }
}

impl Default for TesseractOcrService {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl OcrService for TesseractOcrService {
    async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        // 1. Save temp file
        let mut temp_file =
            NamedTempFile::new().map_err(|e| OcrError::ProcessingFailed(e.to_string()))?;
        temp_file
            .write_all(image_bytes)
            .map_err(|e| OcrError::ProcessingFailed(e.to_string()))?;
        temp_file
            .flush()
            .map_err(|e| OcrError::ProcessingFailed(e.to_string()))?;

        let temp_path = temp_file
            .path()
            .to_str()
            .ok_or_else(|| OcrError::ProcessingFailed("Invalid path".to_string()))?;

        // 2. Run tesseract with Portuguese language
        let output = Command::new("tesseract")
            .args([temp_path, "stdout", "-l", &self.language, "--psm", "6"])
            .output()
            .map_err(|e| OcrError::ProcessingFailed(format!("Tesseract failed: {}", e)))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(OcrError::ProcessingFailed(format!(
                "Tesseract error: {}",
                stderr
            )));
        }

        let text = String::from_utf8_lossy(&output.stdout).to_string();

        // 3. Parse output into structured OcrResult
        let result = self.parse_ocr_text(&text);

        Ok(result)
    }

    async fn process_pdf(&self, _pdf_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        // Convert PDF to images first, then process
        // For simplicity, we'll just return an error for now
        Err(OcrError::UnsupportedFormat(
            "PDF processing not yet implemented".to_string(),
        ))
    }

    fn supported_formats(&self) -> Vec<String> {
        vec![
            "image/png".to_string(),
            "image/jpeg".to_string(),
            "image/tiff".to_string(),
        ]
    }
}

impl TesseractOcrService {
    fn parse_ocr_text(&self, text: &str) -> OcrResult {
        let lines: Vec<&str> = text.lines().collect();

        let mut result = OcrResult::new(Money::ZERO);
        result.confidence = 0.7; // Default confidence for Tesseract

        // Simple pattern matching for Brazilian notas fiscais
        for line in &lines {
            let line = line.trim();

            // Try to extract CNPJ
            if line.contains("CNPJ")
                && result.document_number.is_none()
                && let Some(cnpj) = self.extract_cnpj(line)
            {
                result.document_number = Some(cnpj);
            }

            // Try to extract merchant name (first non-empty line usually)
            if result.merchant_name.is_none() && !line.is_empty() && line.len() > 3 {
                result.merchant_name = Some(line.to_string());
            }

            // Try to extract total amount
            if (line.contains("TOTAL") || line.contains("Total") || line.contains("VALOR"))
                && result.total_amount == Money::ZERO
                && let Some(amount) = self.extract_amount(line)
            {
                result.total_amount = amount;
            }

            // Try to extract items
            if let Some(item) = self.try_parse_item_line(line) {
                result.items.push(item);
            }
        }

        // If no items found but we have total, create a single item
        if result.items.is_empty() && result.total_amount != Money::ZERO {
            result.items.push(OcrItem {
                description: "Total".to_string(),
                quantity: Some(Decimal::ONE),
                unit_price: Some(result.total_amount),
                total_price: result.total_amount,
                category_hint: None,
            });
        }

        // Detect category from merchant name
        if let Some(merchant) = &result.merchant_name {
            result.category_hint = Some(self.detect_category(merchant));
        }

        // Recalculate confidence based on extracted fields
        result.confidence = self.calculate_confidence(&result);

        result
    }

    fn extract_cnpj(&self, line: &str) -> Option<String> {
        // CNPJ pattern: XX.XXX.XXX/XXXX-XX or just numbers
        let cleaned: String = line.chars().filter(|c| c.is_ascii_digit()).collect();
        if cleaned.len() == 14 {
            Some(cleaned)
        } else {
            None
        }
    }

    fn extract_amount(&self, line: &str) -> Option<Money> {
        // Look for patterns like "R$ 1.234,56" or "1.234,56"
        let re = regex::Regex::new(r"(?:R\$\s*)?(\d{1,3}(?:\.\d{3})*,\d{2})").ok()?;
        if let Some(caps) = re.captures(line) {
            let amount_str = &caps[1];
            let cleaned = amount_str.replace('.', "").replace(',', ".");
            if let Ok(reais) = cleaned.parse::<f64>() {
                return Money::from_reais(rust_decimal::Decimal::try_from(reais).unwrap()).ok();
            }
        }
        None
    }

    fn try_parse_item_line(&self, line: &str) -> Option<OcrItem> {
        // Try to parse lines like "1 ARROZ 5KG 25,90 25,90"
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4
            && let (Ok(qty), Ok(unit), Ok(total)) = (
                parts[0].parse::<Decimal>(),
                self.parse_money(parts[parts.len() - 2]),
                self.parse_money(parts[parts.len() - 1]),
            )
        {
            let description = parts[1..parts.len() - 2].join(" ");
            return Some(OcrItem {
                description,
                quantity: Some(qty),
                unit_price: Some(unit),
                total_price: total,
                category_hint: None,
            });
        }
        None
    }

    fn parse_money(&self, s: &str) -> Result<Money, ()> {
        let cleaned = s.replace('.', "").replace(',', ".");
        cleaned
            .parse::<f64>()
            .map(|f| Money::from_reais(rust_decimal::Decimal::try_from(f).unwrap()).unwrap())
            .map_err(|_| ())
    }

    fn detect_category(&self, merchant: &str) -> BillCategory {
        let merchant_lower = merchant.to_lowercase();

        if merchant_lower.contains("água")
            || merchant_lower.contains("saneamento")
            || merchant_lower.contains("corsan")
        {
            BillCategory::UtilityWater
        } else if merchant_lower.contains("energia")
            || merchant_lower.contains("light")
            || merchant_lower.contains("copel")
            || merchant_lower.contains("cemig")
        {
            BillCategory::UtilityElectricity
        } else if merchant_lower.contains("gás")
            || merchant_lower.contains("gas")
            || merchant_lower.contains("comgás")
            || merchant_lower.contains("naturgy")
        {
            BillCategory::UtilityPipedGas
        } else if merchant_lower.contains("mercad")
            || merchant_lower.contains("supermercad")
            || merchant_lower.contains("atacad")
        {
            BillCategory::Market
        } else if merchant_lower.contains("posto")
            || merchant_lower.contains("combust")
            || merchant_lower.contains("shell")
            || merchant_lower.contains("petrobras")
            || merchant_lower.contains("ibr")
        {
            BillCategory::Fuel
        } else if merchant_lower.contains("farmácia") || merchant_lower.contains("droga") {
            BillCategory::Provisions
        } else if merchant_lower.contains("iptu") || merchant_lower.contains("prefeitura") {
            BillCategory::TaxIPTU
        } else if merchant_lower.contains("botijão")
            || merchant_lower.contains("botijao")
            || merchant_lower.contains("gás 13")
        {
            BillCategory::GasCanister
        } else {
            BillCategory::Other
        }
    }

    fn calculate_confidence(&self, result: &OcrResult) -> f32 {
        let mut score = 0.0;
        let mut factors = 0;

        if result.document_number.is_some() {
            score += 1.0;
            factors += 1;
        }
        if result.merchant_name.is_some() {
            score += 1.0;
            factors += 1;
        }
        if result.total_amount != Money::ZERO {
            score += 1.0;
            factors += 1;
        }
        if !result.items.is_empty() {
            score += 1.0;
            factors += 1;
        }
        if result.category_hint.is_some() {
            score += 1.0;
            factors += 1;
        }

        if factors > 0 {
            (score / factors as f32).min(1.0)
        } else {
            0.5
        }
    }
}
