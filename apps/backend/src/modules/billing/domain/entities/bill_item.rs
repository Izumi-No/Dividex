use crate::modules::billing::domain::entities::BillItemSplit;
use crate::modules::billing::domain::errors::BillingError;
use crate::modules::billing::domain::value_objects::{
    BillId, BillItemId, BlameInfo, ItemCategory, SplitMethod,
};
use crate::modules::household::domain::value_objects::Money;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillItem {
    id: BillItemId,
    bill_id: BillId,
    description: String,
    quantity: Decimal,
    unit_price: Money,
    total_price: Money,
    category: Option<ItemCategory>,
    split_method: SplitMethod,
    splits: Vec<BillItemSplit>,
    metadata: serde_json::Value,
    blame: BlameInfo,
}

impl BillItem {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        bill_id: BillId,
        description: String,
        quantity: Decimal,
        unit_price: Money,
        category: Option<ItemCategory>,
        split_method: SplitMethod,
        metadata: serde_json::Value,
        blame: BlameInfo,
    ) -> Result<Self, BillingError> {
        if quantity <= Decimal::ZERO {
            return Err(BillingError::InvalidQuantity);
        }
        let total_price = unit_price.mul(quantity)?;

        Ok(BillItem {
            id: BillItemId::default(),
            bill_id,
            description,
            quantity,
            unit_price,
            total_price,
            category,
            split_method,
            splits: Vec::new(),
            metadata,
            blame,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstruct(
        id: BillItemId,
        bill_id: BillId,
        description: String,
        quantity: Decimal,
        unit_price: Money,
        total_price: Money,
        category: Option<ItemCategory>,
        split_method: SplitMethod,
        splits: Vec<BillItemSplit>,
        metadata: serde_json::Value,
        blame: BlameInfo,
    ) -> Self {
        BillItem {
            id,
            bill_id,
            description,
            quantity,
            unit_price,
            total_price,
            category,
            split_method,
            splits,
            metadata,
            blame,
        }
    }

    pub fn id(&self) -> BillItemId {
        self.id
    }
    pub fn bill_id(&self) -> BillId {
        self.bill_id
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn quantity(&self) -> Decimal {
        self.quantity
    }
    pub fn unit_price(&self) -> Money {
        self.unit_price
    }
    pub fn total_price(&self) -> Money {
        self.total_price
    }
    pub fn category(&self) -> Option<ItemCategory> {
        self.category
    }
    pub fn split_method(&self) -> SplitMethod {
        self.split_method
    }
    pub fn splits(&self) -> &[BillItemSplit] {
        &self.splits
    }
    pub fn metadata(&self) -> &serde_json::Value {
        &self.metadata
    }
    pub fn blame(&self) -> &BlameInfo {
        &self.blame
    }

    pub fn set_blame(&mut self, blame: BlameInfo) {
        self.blame = blame;
    }
    pub fn add_split(&mut self, split: BillItemSplit) {
        self.splits.push(split);
    }
    pub fn set_splits(&mut self, splits: Vec<BillItemSplit>) {
        self.splits = splits;
    }

    pub fn validate_splits(&self) -> Result<(), BillingError> {
        if self.splits.is_empty() {
            return Err(BillingError::NoSplits);
        }
        let total_weight: u32 = self.splits.iter().map(|s| s.weight().basis_points()).sum();
        if total_weight != 10000 {
            return Err(BillingError::InvalidWeightSum);
        }
        let sum: Money = self
            .splits
            .iter()
            .try_fold(Money::ZERO, |acc, s| acc.add(s.amount_calculated()))?;
        if sum != self.total_price {
            return Err(BillingError::ItemSplitAmountMismatch);
        }
        Ok(())
    }
}
