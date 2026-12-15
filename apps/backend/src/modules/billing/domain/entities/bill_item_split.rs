use crate::modules::billing::domain::errors::BillingError;
use crate::modules::billing::domain::value_objects::{BillItemId, BillItemSplitId};
use crate::modules::household::domain::value_objects::{MemberId, Money, Weight};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillItemSplit {
    id: BillItemSplitId,
    bill_item_id: BillItemId,
    member_id: MemberId,
    weight: Weight,
    amount_calculated: Money,
    is_custom: bool,
}

impl BillItemSplit {
    pub fn new(
        bill_item_id: BillItemId,
        member_id: MemberId,
        weight: Weight,
        total_amount: Money,
        is_custom: bool,
    ) -> Result<Self, BillingError> {
        let amount_calculated = total_amount.mul(weight.as_decimal())?;

        Ok(BillItemSplit {
            id: BillItemSplitId::default(),
            bill_item_id,
            member_id,
            weight,
            amount_calculated,
            is_custom,
        })
    }

    pub fn reconstruct(
        id: BillItemSplitId,
        bill_item_id: BillItemId,
        member_id: MemberId,
        weight: Weight,
        amount_calculated: Money,
        is_custom: bool,
    ) -> Self {
        BillItemSplit {
            id,
            bill_item_id,
            member_id,
            weight,
            amount_calculated,
            is_custom,
        }
    }

    pub fn id(&self) -> BillItemSplitId {
        self.id
    }
    pub fn bill_item_id(&self) -> BillItemId {
        self.bill_item_id
    }
    pub fn member_id(&self) -> MemberId {
        self.member_id
    }
    pub fn weight(&self) -> Weight {
        self.weight
    }
    pub fn amount_calculated(&self) -> Money {
        self.amount_calculated
    }
    pub fn set_amount_calculated(&mut self, amount: Money) {
        self.amount_calculated = amount;
    }
    pub fn is_custom(&self) -> bool {
        self.is_custom
    }

    pub fn recalculate(&mut self, total_amount: Money) -> Result<(), BillingError> {
        self.amount_calculated = total_amount.mul(self.weight.as_decimal())?;
        Ok(())
    }
}
