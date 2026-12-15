use crate::modules::billing::domain::errors::BillingError;
use crate::modules::billing::domain::value_objects::{BillId, BillSplitId, BlameInfo};
use crate::modules::household::domain::value_objects::{MemberId, Money, Weight};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillSplit {
    id: BillSplitId,
    bill_id: BillId,
    member_id: MemberId,
    weight: Weight,
    amount_calculated: Money,
    is_custom: bool,
    blame: BlameInfo,
}

impl BillSplit {
    pub fn new(
        bill_id: BillId,
        member_id: MemberId,
        weight: Weight,
        total_amount: Money,
        is_custom: bool,
        blame: BlameInfo,
    ) -> Result<Self, BillingError> {
        let amount_calculated = total_amount.mul(weight.as_decimal())?;

        Ok(BillSplit {
            id: BillSplitId::default(),
            bill_id,
            member_id,
            weight,
            amount_calculated,
            is_custom,
            blame,
        })
    }

    pub fn reconstruct(
        id: BillSplitId,
        bill_id: BillId,
        member_id: MemberId,
        weight: Weight,
        amount_calculated: Money,
        is_custom: bool,
        blame: BlameInfo,
    ) -> Self {
        BillSplit {
            id,
            bill_id,
            member_id,
            weight,
            amount_calculated,
            is_custom,
            blame,
        }
    }

    pub fn id(&self) -> BillSplitId {
        self.id
    }
    pub fn bill_id(&self) -> BillId {
        self.bill_id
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
    pub fn blame(&self) -> &BlameInfo {
        &self.blame
    }
}
