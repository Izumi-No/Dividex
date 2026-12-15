use crate::modules::billing::domain::value_objects::{BillCategory, ItemCategory};
use crate::modules::household::domain::value_objects::Money;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::Date;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrResult {
    pub document_number: Option<String>,
    pub merchant_name: Option<String>,
    pub issue_date: Option<Date>,
    pub due_date: Option<Date>,
    pub total_amount: Money,
    pub items: Vec<OcrItem>,
    pub category_hint: Option<BillCategory>,
    pub confidence: f32,
    pub raw_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrItem {
    pub description: String,
    pub quantity: Option<Decimal>,
    pub unit_price: Option<Money>,
    pub total_price: Money,
    pub category_hint: Option<ItemCategory>,
}

impl OcrResult {
    pub fn new(total_amount: Money) -> Self {
        Self {
            document_number: None,
            merchant_name: None,
            issue_date: None,
            due_date: None,
            total_amount,
            items: Vec::new(),
            category_hint: None,
            confidence: 0.0,
            raw_text: None,
        }
    }

    pub fn is_brazilian_fiscal_document(&self) -> bool {
        // Check for Brazilian fiscal document indicators
        self.document_number.as_ref().map(|n| n.len() == 44).unwrap_or(false) || // chave de acesso
        self.merchant_name.as_ref().map(|n| n.contains("CNPJ") || n.contains("NOTA FISCAL")).unwrap_or(false)
    }
}
