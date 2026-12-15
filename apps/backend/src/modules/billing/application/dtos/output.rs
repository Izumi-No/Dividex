use crate::modules::billing::domain::aggregates::Bill;
use crate::modules::billing::domain::entities::{BillItem, BillSplit, BillItemSplit};
use crate::modules::billing::domain::value_objects::{BlameInfo, InsertionSource};
use crate::modules::household::domain::value_objects::Money;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillView {
    pub id: Uuid,
    pub household_id: Uuid,
    pub bill_type_id: Option<Uuid>,
    pub name: String,
    pub category: String,
    pub period_start: Date,
    pub period_end: Date,
    pub total_amount: MoneyView,
    pub status: String,
    pub split_method: String,
    pub notes: Option<String>,
    pub created_by: Uuid,
    pub items: Vec<BillItemView>,
    pub splits: Vec<BillSplitView>,
    pub created_at: OffsetDateTime,
    pub confirmed_at: Option<OffsetDateTime>,
    pub settled_at: Option<OffsetDateTime>,
    pub blame: BlameInfoView,
}

impl From<&Bill> for BillView {
    fn from(bill: &Bill) -> Self {
        Self {
            id: bill.id().into(),
            household_id: bill.household_id().into(),
            bill_type_id: bill.bill_type_id().map(|id| id.into()),
            name: bill.name().to_string(),
            category: bill.category().to_string(),
            period_start: bill.period().start(),
            period_end: bill.period().end(),
            total_amount: MoneyView::from(bill.total_amount()),
            status: bill.status().to_string(),
            split_method: bill.split_method().to_string(),
            notes: bill.notes().map(|s| s.to_string()),
            created_by: bill.created_by().into(),
            items: bill.items().iter().map(BillItemView::from).collect(),
            splits: bill.splits().iter().map(BillSplitView::from).collect(),
            created_at: bill.created_at(),
            confirmed_at: bill.confirmed_at(),
            settled_at: bill.settled_at(),
            blame: BlameInfoView::from(bill.blame()),
        }
    }
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillItemView {
    pub id: Uuid,
    pub description: String,
    pub quantity: rust_decimal::Decimal,
    pub unit_price: MoneyView,
    pub total_price: MoneyView,
    pub category: Option<String>,
    pub split_method: String,
    pub splits: Vec<BillItemSplitView>,
    pub blame: BlameInfoView,
}

impl From<&BillItem> for BillItemView {
    fn from(item: &BillItem) -> Self {
        Self {
            id: item.id().into(),
            description: item.description().to_string(),
            quantity: item.quantity(),
            unit_price: MoneyView::from(item.unit_price()),
            total_price: MoneyView::from(item.total_price()),
            category: item.category().map(|c| c.to_string()),
            split_method: item.split_method().to_string(),
            splits: item.splits().iter().map(BillItemSplitView::from).collect(),
            blame: BlameInfoView::from(item.blame()),
        }
    }
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillSplitView {
    pub id: Uuid,
    pub member_id: Uuid,
    pub weight_bps: u32,
    pub amount_calculated: MoneyView,
    pub is_custom: bool,
    pub blame: BlameInfoView,
}

impl From<&BillSplit> for BillSplitView {
    fn from(split: &BillSplit) -> Self {
        Self {
            id: split.id().into(),
            member_id: split.member_id().into(),
            weight_bps: split.weight().basis_points(),
            amount_calculated: MoneyView::from(split.amount_calculated()),
            is_custom: split.is_custom(),
            blame: BlameInfoView::from(split.blame()),
        }
    }
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillItemSplitView {
    pub id: Uuid,
    pub bill_item_id: Uuid,
    pub member_id: Uuid,
    pub weight_bps: u32,
    pub amount_calculated: MoneyView,
    pub is_custom: bool,
}

impl From<&BillItemSplit> for BillItemSplitView {
    fn from(split: &BillItemSplit) -> Self {
        Self {
            id: split.id().into(),
            bill_item_id: split.bill_item_id().into(),
            member_id: split.member_id().into(),
            weight_bps: split.weight().basis_points(),
            amount_calculated: MoneyView::from(split.amount_calculated()),
            is_custom: split.is_custom(),
        }
    }
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyView {
    pub cents: i64,
    pub reais: String, // Formatted as "R$ 1.234,56"
}

impl From<Money> for MoneyView {
    fn from(money: Money) -> Self {
        Self {
            cents: money.cents(),
            reais: money.to_string(),
        }
    }
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlameInfoView {
    pub inserted_by: Uuid,
    pub inserted_at: OffsetDateTime,
    pub source: String,
    pub ocr_metadata: Option<OcrMetadataView>,
}

impl From<&BlameInfo> for BlameInfoView {
    fn from(blame: &BlameInfo) -> Self {
        Self {
            inserted_by: blame.inserted_by().into(),
            inserted_at: blame.inserted_at(),
            source: match blame.source() {
                InsertionSource::Manual => "Manual".to_string(),
                InsertionSource::OCR => "OCR".to_string(),
            },
            ocr_metadata: blame.ocr_metadata().map(OcrMetadataView::from),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrMetadataView {
    pub provider: String,
    pub confidence: f32,
    pub raw_text: Option<String>,
    pub document_type: Option<String>,
}

impl From<&crate::modules::billing::domain::value_objects::OcrMetadata> for OcrMetadataView {
    fn from(meta: &crate::modules::billing::domain::value_objects::OcrMetadata) -> Self {
        Self {
            provider: meta.provider.clone(),
            confidence: meta.confidence,
            raw_text: meta.raw_text.clone(),
            document_type: meta.document_type.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategorySpendingDto {
    pub category: String,
    pub total_amount: MoneyView,
    pub bill_count: u32,
}

