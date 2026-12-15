use crate::modules::billing::application::errors::ApplicationError;
use crate::modules::billing::domain::entities::BillSplit;
use crate::modules::billing::domain::value_objects::{BillId, BlameInfo};
use crate::modules::household::domain::value_objects::MemberId;
use crate::modules::household::domain::value_objects::{Money, Weight};
use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct UpdateBillSplitsCommand {
    pub bill_id: BillId,
    pub splits: Vec<BillSplit>,
    pub blame: BlameInfo,
}

impl UpdateBillSplitsCommand {
    pub fn try_from_input(
        bill_id: BillId,
        splits_input: Vec<UpdateBillSplitInput>,
        total_amount: Money,
        blame: BlameInfo,
    ) -> Result<Self, ApplicationError> {
        let splits: Result<Vec<BillSplit>, ApplicationError> = splits_input
            .into_iter()
            .map(|s| {
                let weight = Weight::from_basis_points(s.weight_bps)
                    .map_err(|e| ApplicationError::Validation(e.to_string()))?;
                let split = BillSplit::new(
                    bill_id,
                    s.member_id,
                    weight,
                    total_amount,
                    s.is_custom,
                    blame.clone(),
                )
                .map_err(|e| ApplicationError::Validation(e.to_string()))?;
                Ok(split)
            })
            .collect();

        Ok(Self {
            bill_id,
            splits: splits?,
            blame,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateBillSplitInput {
    pub member_id: MemberId,
    pub weight_bps: u32,
    pub is_custom: bool,
}
